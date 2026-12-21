//! Chrome on this computer, brought into the profile once the first sync after "Yes, I'm in" is
//! done (`app::account::chrome`), with no import step of its own: bookmarks and history into the
//! profile, saved passwords into the vault, Chrome Web Store extensions onto the list of those to
//! install, and what those extensions keep in `chrome.storage` into their copies here
//! (`chrome_extension_data.rs`). The next sync carries them to the account's other devices.

use std::sync::Mutex;

use browser_core::PendingExtension;
use gpui::{AppContext as _, Context, Window};

use crate::{
    app::{
        account::chrome::{self, Brought, Found},
        permission_guide::{self, Ask},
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
        let choices = &self.profile.preferences.account;
        let passwords = choices.syncs("passwords")
            && crate::app::policy::current().password_manager_enabled != Some(false);
        let addresses = choices.syncs("autofill");
        let store = self
            .private_store()
            .filter(|_| passwords || addresses)
            .map(|store| (store, passwords, addresses));
        let folder = crate::app::profile_folder(profile, cx);
        let task = cx.background_spawn(async move {
            let outcome = read_and_save(email, store);
            if let Outcome::Brought(brought, _) = &outcome {
                crate::icons::bring_site_icons(&folder, &brought.icons);
            }
            outcome
        });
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
                // happens at the first sync after Sid is given Full Disk Access and reopened. System
                // Settings opens at the list, with a card under it to drag Sid in with.
                if self.profile_id.is_some_and(first_time_blocked) {
                    self.internal_pages.status(
                        crate::locale::t(
                            "macOS keeps Chrome’s bookmarks, history and extensions from Sid. Drag Sid into System Settings > Privacy & Security > Full Disk Access, as the card under System Settings shows, then quit and reopen Sid: they come along at the next sync.",
                        ),
                        true,
                    );
                    permission_guide::show(
                        Ask {
                            pane: SystemPane::FullDiskAccess,
                            why: crate::locale::t(
                                "Sid needs it to bring Chrome’s bookmarks, history and extensions.",
                            ),
                            then: crate::locale::t(
                                "Chrome’s data comes along when Sid opens again.",
                            ),
                        },
                        cx,
                    );
                    self.refresh_settings_page();
                }
                return;
            }
            Outcome::Brought(brought, saved) => (brought, saved),
        };
        let (passwords, addresses) = (passwords.passwords, passwords.addresses);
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
        let extension_data = self.bring_chrome_extension_data(brought.extension_data);
        let (bookmarks, history) =
            self.profile
                .bring_browser_data("Chrome".into(), brought.bookmarks, brought.history);
        self.save_profile();
        let mut message = crate::locale::phrase(
            "Brought from Chrome: {} bookmarks, {} history entries, {} extensions, {} passwords and {} addresses.",
            &[&bookmarks, &history, &extensions, &passwords, &addresses],
        );
        if extension_data > 0 {
            message.push('\n');
            message.push_str(&crate::locale::phrase(
                "The data of {} extensions came along from Chrome.",
                &[&extension_data],
            ));
        }
        if extensions > 0 && !self.engine.installs_synced_extensions() {
            // This build of the engine cannot add them by itself, as Chrome Sync does: each waits
            // under Sync status, with its Chrome Web Store page.
            message.push('\n');
            message.push_str(crate::locale::t(
                "Add the extensions from the list under Sync status: each opens its Chrome Web Store page.",
            ));
        }
        for error in &brought.errors {
            message.push('\n');
            message.push_str(error);
        }
        self.internal_pages
            .status(message, !brought.errors.is_empty());
        self.refresh_settings_page();
        cx.notify();
    }
}

/// What reading Chrome came to.
enum Outcome {
    Missing,
    Blocked,
    /// Chrome's data, and how many of its passwords and addresses were saved.
    Brought(Box<Brought>, Saved),
}

/// How many of Chrome's passwords and addresses went into the vault.
#[derive(Default)]
struct Saved {
    passwords: usize,
    addresses: usize,
}

/// Chrome's data for the account `email`, its new passwords and addresses already saved in the
/// vault `store` (with whether each is wanted); with the numbers saved.
fn read_and_save(email: Option<String>, store: Option<(Store, bool, bool)>) -> Outcome {
    let mut errors = Vec::new();
    let mut what = chrome::Saved {
        sign_ins: None,
        addresses: None,
    };
    if let Some((store, passwords, addresses)) = &store {
        match store.summaries() {
            Ok(summaries) => {
                what.sign_ins = passwords.then(|| {
                    summaries
                        .iter()
                        .filter(|summary| summary.kind == RecordKind::Login)
                        .map(|summary| (summary.title.clone(), summary.detail.clone()))
                        .collect()
                });
                what.addresses = addresses.then(|| {
                    summaries
                        .iter()
                        .filter_map(|summary| summary.address.as_ref())
                        .map(chrome::address_fingerprint)
                        .collect()
                });
            }
            Err(error) => errors.push(format!("Passwords: {error}")),
        }
    }
    let mut brought = match chrome::read(email.as_deref(), Some(&what)) {
        Found::Missing => return Outcome::Missing,
        Found::Blocked => return Outcome::Blocked,
        Found::Read(brought) => brought,
    };
    brought.errors.append(&mut errors);
    let mut saved = Saved::default();
    if let Some((store, _, _)) = store {
        for login in std::mem::take(&mut brought.logins) {
            match store.update(Change::Save {
                id: None,
                record: Record::Login(login),
            }) {
                Ok(_) => saved.passwords += 1,
                Err(error) => {
                    brought.errors.push(format!("Passwords: {error}"));
                    break;
                }
            }
        }
        for address in std::mem::take(&mut brought.addresses) {
            match store.update(Change::Save {
                id: None,
                record: Record::Address(address),
            }) {
                Ok(_) => saved.addresses += 1,
                Err(error) => {
                    brought.errors.push(format!("Addresses: {error}"));
                    break;
                }
            }
        }
    }
    Outcome::Brought(Box::new(brought), saved)
}
