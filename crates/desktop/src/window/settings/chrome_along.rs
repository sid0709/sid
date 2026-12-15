//! Chrome on this computer, brought into the profile once the first sync after "Yes, I'm in" is
//! done (`app::account::chrome`), with no import step of its own: bookmarks and history into the
//! profile, saved passwords into the vault, Chrome Web Store extensions onto the list of those to
//! install. The next sync carries them to the account's other devices.

use std::sync::Mutex;

use browser_core::PendingExtension;
use gpui::{AppContext as _, Context, Window};

use crate::{
    app::account::chrome::{self, Brought},
    private_data::{Change, Record, RecordKind, Store},
    window::BrowserWindow,
};

/// The profiles whose Chrome is being read, so that two windows of one profile read it once.
static BRINGING: Mutex<Vec<u64>> = Mutex::new(Vec::new());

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

    fn brought_chrome(&mut self, outcome: Option<(Brought, usize)>, cx: &mut Context<Self>) {
        self.refresh_shared_profile(cx);
        if !self.profile.preferences.account.bring_chrome {
            return;
        }
        self.profile.preferences.account.bring_chrome = false;
        let Some((brought, passwords)) = outcome else {
            // No Chrome on this computer: nothing to bring, and nothing to say.
            self.save_profile();
            return;
        };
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
        for error in &brought.errors {
            message.push('\n');
            message.push_str(error);
        }
        self.internal_pages.status(message, !brought.errors.is_empty());
        self.refresh_settings_page();
        cx.notify();
    }
}

/// Chrome's data for the account `email`, its new passwords already saved in `store`; with the
/// number saved. Nothing when Chrome is not on this computer.
fn read_and_save(email: Option<String>, store: Option<Store>) -> Option<(Brought, usize)> {
    let saved = store.as_ref().map(saved_sign_ins);
    let (saved, mut errors) = match saved {
        Some(Ok(saved)) => (Some(saved), Vec::new()),
        Some(Err(error)) => (None, vec![format!("Passwords: {error}")]),
        None => (None, Vec::new()),
    };
    let mut brought = chrome::read(email.as_deref(), saved.as_deref())?;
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
    Some((brought, added))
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
