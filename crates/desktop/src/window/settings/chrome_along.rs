//! Chrome on this computer, brought into the profile once the first sync after "Yes, I'm in" is
//! done (`app::account::chrome`), with no import step of its own: bookmarks and history into the
//! profile, saved passwords into the vault, Chrome Web Store extensions onto the list of those to
//! install. The next sync carries them to the account's other devices.

use std::sync::Mutex;

use browser_core::PendingExtension;
use gpui::{AppContext as _, Context, Window};

use crate::{
    app::{
        account::chrome::{self, Brought, Found},
        system_pane::SystemPane,
    },
    private_data::{Change, Record, RecordKind, Store},
    window::BrowserWindow,
};

/// The profiles whose Chrome is being read, so that two windows of one profile read it once.
static BRINGING: Mutex<Vec<u64>> = Mutex::new(Vec::new());

/// The profiles already told, since Sid started, that macOS keeps Chrome's data from Sid: the
/// bringing waits for Full Disk Access and tries again after each sync without saying it again.
static TOLD_BLOCKED: Mutex<Vec<u64>> = Mutex::new(Vec::new());

fn first_time_blocked(profile: u64) -> bool {
    let mut told = TOLD_BLOCKED
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if told.contains(&profile) {
        return false;
    }
    told.push(profile);
    true
}

fn bringing(profile: u64, start: bool) -> bool {
    let mut bringing = BRINGING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let already = bringing.contains(&profile);
    if start && !already {
        bringing.push(profile);
    } else if !start {
        bringing.retain(|id| *id != profile);
    }
    already
}

impl BrowserWindow {
    /// "Sync now" brings Chrome on this computer again, as after "Yes, I'm in", when the profile
    /// is signed in and syncs what Chrome holds. Chrome is on this computer, so it is read at once,
    /// not after the sync; what it adds goes out with the next one. What the profile already has
    /// is left out, so pressing it again adds only what is new in Chrome; a refusal by macOS is
    /// said again.
    pub(in crate::window) fn bring_chrome_again(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let choices = &self.profile.preferences.account;
        let wanted = ["bookmarks", "history", "extensions", "passwords"]
            .into_iter()
            .any(|collection| choices.syncs(collection));
        if !wanted || self.signed_in_account().is_none() {
            return;
        }
        if let Some(profile) = self.profile_id {
            TOLD_BLOCKED
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .retain(|id| *id != profile);
        }
        self.profile.preferences.account.bring_chrome = true;
        self.save_profile();
        self.bring_chrome_if_due(window, cx);
    }

    /// Called after each sync: once "Yes, I'm in" asked for it, reads Chrome off the window's
    /// thread and brings what it found.
    pub(in crate::window) fn bring_chrome_if_due(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(profile) = self.profile_id else {
            return;
        };
        if !self.profile.preferences.account.bring_chrome
            || self.signed_in_account().is_none()
            || bringing(profile, true)
        {
            return;
        }
        let email = self.account_email();
        let passwords = self.profile.preferences.account.syncs("passwords")
            && crate::app::policy::current().password_manager_enabled != Some(false);
        let store = self.private_store().filter(|_| passwords);
        let task = cx.background_spawn(async move { read_and_save(email, store) });
        cx.spawn_in(window, async move |view, cx| {
            let outcome = task.await;
            let _ = view.update_in(cx, |browser, _, cx| browser.brought_chrome(outcome, cx));
            bringing(profile, false);
        })
        .detach();
    }

    fn brought_chrome(&mut self, outcome: Outcome, cx: &mut Context<Self>) {
        self.refresh_shared_profile(cx);
        if !self.profile.preferences.account.bring_chrome {
            return;
        }
        let (brought, passwords) = match outcome {
            Outcome::Missing => {
                // No Chrome on this computer, or no profile of it: nothing to bring.
                self.profile.preferences.account.bring_chrome = false;
                self.save_profile();
                self.internal_pages.status(
                    crate::locale::t("Sid found no Chrome profile on this computer to bring."),
                    false,
                );
                self.refresh_settings_page();
                return;
            }
            Outcome::Blocked => {
                // Chrome is here, but macOS keeps its data from Sid. The bringing stays due, so it
                // happens at the first sync after Sid is given Full Disk Access and reopened.
                if self.profile_id.is_some_and(first_time_blocked) {
                    self.internal_pages.status(
                        crate::locale::t(
                            "macOS keeps Chrome’s bookmarks, history and extensions from Sid. Turn Sid on in System Settings > Privacy & Security > Full Disk Access, then quit and reopen Sid: they come along at the next sync.",
                        ),
                        true,
                    );
                    if let Some(address) = SystemPane::FullDiskAccess.address() {
                        cx.open_url(address);
                    }
                    self.refresh_settings_page();
                }
                return;
            }
            Outcome::Brought(brought, passwords) => (brought, passwords),
        };
        self.profile.preferences.account.bring_chrome = false;
        let installed: Vec<String> = self
            .extension_bar
            .all()
            .iter()
            .map(|extension| extension.id.clone())
            .collect();
        let pending = &mut self.profile.preferences.account.pending_extensions;
        let before = pending.len();
        for extension in brought.extensions {
            if !installed.contains(&extension.id) {
                pending.insert(
                    extension.id,
                    PendingExtension {
                        name: extension.name,
                        version: extension.version,
                    },
                );
            }
        }
        let extensions = pending.len() - before;
        let (bookmarks, history) =
            self.profile
                .bring_browser_data("Chrome".into(), brought.bookmarks, brought.history);
        self.save_profile();
        let mut message = crate::locale::phrase(
            "Brought from Chrome: {} bookmarks, {} history entries, {} extensions and {} passwords.",
            &[&bookmarks, &history, &extensions, &passwords],
        );
        if extensions > 0 && !self.engine.installs_synced_extensions() {
            // This build of the engine cannot add them by itself, as Chrome Sync does: each waits
            // under Sync status, with its Chrome Web Store page.
            message.push('\n');
            message.push_str(&crate::locale::t(
                "Add the extensions from the list under Sync status: each opens its Chrome Web Store page.",
            ));
        }
        for error in &brought.errors {
            message.push('\n');
            message.push_str(error);
        }
        self.internal_pages.status(message, !brought.errors.is_empty());
        self.refresh_settings_page();
        cx.notify();
    }
}

/// What reading Chrome came to.
enum Outcome {
    Missing,
    Blocked,
    /// Chrome's data, and the number of its passwords saved.
    Brought(Brought, usize),
}

/// Chrome's data for the account `email`, its new passwords already saved in `store`; with the
/// number saved.
fn read_and_save(email: Option<String>, store: Option<Store>) -> Outcome {
    let saved = store.as_ref().map(saved_sign_ins);
    let (saved, mut errors) = match saved {
        Some(Ok(saved)) => (Some(saved), Vec::new()),
        Some(Err(error)) => (None, vec![format!("Passwords: {error}")]),
        None => (None, Vec::new()),
    };
    let mut brought = match chrome::read(email.as_deref(), saved.as_deref()) {
        Found::Missing => return Outcome::Missing,
        Found::Blocked => return Outcome::Blocked,
        Found::Read(brought) => brought,
    };
    brought.errors.append(&mut errors);
    let mut added = 0;
    if let Some(store) = store {
        for login in std::mem::take(&mut brought.logins) {
            match store.update(Change::Save {
                id: None,
                record: Record::Login(login),
            }) {
                Ok(_) => added += 1,
                Err(error) => {
                    brought.errors.push(format!("Passwords: {error}"));
                    break;
                }
            }
        }
    }
    Outcome::Brought(brought, added)
}

/// The vault's sign-ins as (site, username).
fn saved_sign_ins(store: &Store) -> Result<Vec<(String, String)>, String> {
    Ok(store
        .summaries()?
        .into_iter()
        .filter(|summary| summary.kind == RecordKind::Login)
        .map(|summary| (summary.title, summary.detail))
        .collect())
}
