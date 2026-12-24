use std::sync::Arc;

use futures::StreamExt as _;
use gpui::{ClipboardItem, Context, PromptLevel, Window};

use crate::{
    app::account::{AccountService, Command, GooglePurpose, SyncUpdate, server_address, sync},
    services::sign_in::Provider,
    window::BrowserWindow,
};

impl BrowserWindow {
    pub(crate) fn signed_in_account(&self) -> Option<Arc<::account::Account>> {
        self.account.as_ref()?.signed_in_account()
    }

    /// The signed-in account's address, for the profile menu: an account made with Google may
    /// have none.
    pub(crate) fn account_email(&self) -> Option<String> {
        self.signed_in_account()?;
        self.account
            .as_ref()?
            .view()
            .email
            .filter(|email| !email.is_empty())
    }

    pub(in crate::window) fn watch_account(&mut self, cx: &mut Context<Self>) {
        let Some(account) = self.account.as_ref() else {
            return;
        };
        let revision = account.revision();
        if self.account_revision == revision {
            return;
        }
        self.account_revision = revision;
        self.internal_pages.set_account(Some(account.view()));
        self.account_changed_for_aliases();
        if let Some(profile) = self.profile_id {
            let account = self.signed_in_account();
            crate::app::ip_protection::set_account(profile, account.as_ref(), cx);
            self.refresh_ip_protection(cx);
        }
        if self
            .tabs
            .active()
            .is_some_and(|tab| tab.address == "sid://settings/account")
        {
            self.refresh_settings_page();
        }
        cx.notify();
    }

    pub(super) fn run_account_command(&mut self, command: Command) {
        let Some(account) = self.account.clone() else {
            return;
        };
        let server = match &command {
            Command::Authenticate(details) if self.signed_in_account().is_none() => {
                Some(details.server.clone())
            }
            Command::ProviderSignIn { server, .. } if self.signed_in_account().is_none() => {
                Some(server.clone())
            }
            _ => None,
        };
        if account.send(command) {
            if let Some(server) = server {
                let choices = &mut self.profile.preferences.account;
                choices.server = server;
                // Nothing syncs until the person answers Chrome's question, once the sign-in is done.
                choices.sync_everything = false;
                choices.sync.clear();
                self.ask_sync_after_sign_in = true;
                self.save_profile();
            }
        } else {
            self.internal_pages
                .status("The account service is busy. Try again shortly.", true);
            self.refresh_settings_page();
        }
    }

    pub(in crate::window) fn sync_profile(
        &self,
        manual: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(account), Some(profile_id)) = (&self.account, self.profile_id) else {
            return;
        };
        if !self.profile.preferences.account.syncs_anything() {
            return;
        }
        let Some(device) = self
            .signed_in_account()
            .and_then(|account| account.device_id().ok())
        else {
            return;
        };
        let current_window = window.window_handle().window_id();
        let Some(mut pending) = account.begin_sync(
            || {
                let enabled = &self.profile.preferences.account;
                let windows = if enabled.syncs("tabs") {
                    let mut windows = vec![sync::capture_window(&self.tabs)];
                    windows.extend(crate::app::other_profile_tabs(
                        profile_id,
                        current_window,
                        cx,
                    ));
                    windows
                } else {
                    Vec::new()
                };
                let extensions = if enabled.syncs("extensions") {
                    self.extension_bar
                        .all()
                        .iter()
                        .filter(|extension| !extension.unpacked)
                        .map(|extension| sync::SyncedExtension {
                            id: extension.id.clone(),
                            name: extension.name.clone(),
                            version: extension.install_version.clone(),
                        })
                        .collect()
                } else {
                    Vec::new()
                };
                let look = crate::app::directory(cx)
                    .get(profile_id)
                    .map(sync::ProfileLook::of);
                sync::Input {
                    device,
                    profile: self.profile.clone(),
                    look,
                    windows,
                    extensions,
                    extension_settings: self.extension_settings_for_sync(),
                }
            },
            manual,
        ) else {
            return;
        };
        cx.spawn_in(window, async move |view, cx| {
            // Each collection is taken as it lands, so that bookmarks and extensions are there
            // long before a large history is.
            while let Some(update) = pending.receiver.next().await {
                let (mut output, done) = match update {
                    SyncUpdate::Part(output) => (output, false),
                    SyncUpdate::Done(Ok(output)) => (output, true),
                    SyncUpdate::Done(Err(_)) => return,
                };
                let extension_settings = std::mem::take(&mut output.extension_settings);
                let applied = view.update_in(cx, |browser, _, cx| browser.take_synced(&output, cx));
                let ours = matches!(applied, Ok(Some(_)));
                if let Ok(Some(applied)) = applied {
                    pending.applied(applied);
                }
                let shown = view.update_in(cx, |browser, window, cx| {
                    browser.install_synced_extensions(cx);
                    if done {
                        browser.bring_chrome_if_due(window, cx);
                        if ours {
                            browser.write_synced_extension_settings(extension_settings);
                        }
                    }
                });
                if shown.is_err() {
                    return;
                }
            }
        })
        .detach();
    }

    /// Puts what a sync brought into this window's profile. None when it was another device's.
    fn take_synced(
        &mut self,
        output: &sync::Output,
        cx: &mut Context<Self>,
    ) -> Option<sync::Applied> {
        let device = self.signed_in_account()?.device_id().ok()?;
        if device != output.device {
            return None;
        }
        self.refresh_shared_profile(cx);
        let previous = self.profile.clone();
        let applied = output.apply(&mut self.profile);
        self.apply_synced_look(output, cx);
        if previous != self.profile {
            self.commit_profile_changes();
            self.engine.set_internal_appearance(self.is_light());
            self.publish_internal_pages(cx);
            cx.notify();
        }
        // Icons are kept beside the profile: nothing above says that the bookmarks have new ones.
        if output.icons_changed {
            cx.refresh_windows();
        }
        Some(applied)
    }

    /// The profile's name, color and picture as the account's other devices have them. A name another profile here
    /// already has is not taken.
    fn apply_synced_look(&mut self, output: &sync::Output, cx: &mut Context<Self>) {
        let Some(id) = self.profile_id else {
            return;
        };
        let Some(current) = crate::app::directory(cx).get(id).map(sync::ProfileLook::of) else {
            return;
        };
        let Some(look) = output.look(&current) else {
            return;
        };
        let _ = crate::app::update_profiles(cx, |profiles| {
            if look.name != current.name {
                let _ = profiles.rename(id, &look.name);
            }
            profiles.set_color(id, look.color)?;
            profiles.set_picture(id, look.picture)
        });
    }

    pub(super) fn set_account_sync(&mut self, collection: ::account::Collection, on: bool) {
        // While everything syncs, the switches only show it, as in Chrome.
        if self.signed_in_account().is_none() || self.profile.preferences.account.sync_everything {
            return;
        }
        let choices = &mut self.profile.preferences.account.sync;
        if on {
            choices.insert(collection.name().into());
        } else {
            choices.remove(collection.name());
        }
        self.save_profile();
        self.refresh_settings_page();
    }

    /// "Sync everything" or "Customize sync".
    pub(super) fn set_account_sync_everything(&mut self, everything: bool) {
        if self.signed_in_account().is_none()
            || self.profile.preferences.account.sync_everything == everything
        {
            return;
        }
        sync::choose_everything(&mut self.profile.preferences.account, everything);
        self.save_profile();
        self.refresh_settings_page();
    }

    /// A new profile's first window asks, as Chrome's does, whether to sign in.
    pub(crate) fn offer_sign_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.account.is_none() || self.signed_in_account().is_some() {
            return;
        }
        let t = crate::locale::t;
        let answer = window.prompt(
            PromptLevel::Info,
            t("Set up your new Sid profile"),
            Some(t(
                "Sign in to get your bookmarks, passwords, and more on all your devices.",
            )),
            &[t("Sign in"), t("Continue without an account")],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            if let Ok(0) = answer.await {
                let _ =
                    view.update_in(cx, |browser, window, cx| browser.sign_in_to_sid(window, cx));
            }
        })
        .detach();
    }

    /// Once a sign-in this window asked for is done, Chrome's question: "Yes, I'm in" syncs
    /// everything, and "No thanks" leaves the profile signed in with nothing synced. A new
    /// account's recovery key, which only this device can show, is offered next.
    pub(in crate::window) fn ask_sync_if_due(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ask_sync_after_sign_in || self.signed_in_account().is_none() {
            return;
        }
        // What the account is like decides the words: wait until the server has said.
        let Some(view) = self.account.as_ref().map(|account| account.view()) else {
            return;
        };
        if view.loading {
            return;
        }
        self.ask_sync_after_sign_in = false;
        let t = crate::locale::t;
        // A new account's first question says where its key goes, before anything does.
        let new_account = view.created_here && view.key_copy == Some(false) && !view.password;
        let detail = if new_account {
            t("Sync your bookmarks, passwords, history and more on all your devices. Sid encrypts them on this device before they sync. So that a new device needs only your sign-in, Sid keeps an encrypted copy of your key. To keep the key on your devices only, use end-to-end encryption.")
        } else {
            t("Sync your bookmarks, passwords, history and more on all your devices. Sid encrypts them on this device before they sync.")
        };
        let mut buttons = vec![t("Yes, I’m in"), t("No thanks")];
        if new_account {
            buttons.push(t("Use end-to-end encryption"));
        }
        let answer = window.prompt(
            PromptLevel::Info,
            t("Turn on sync?"),
            Some(detail),
            &buttons,
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            let answer = answer.await;
            let (sync, keep_copy) = match answer {
                Ok(0) => (true, new_account),
                Ok(2) => (true, false),
                _ => (false, false),
            };
            let _ = view.update_in(cx, |browser, window, cx| {
                if sync {
                    // Chrome on this computer comes along after the first sync.
                    browser.profile.preferences.account.bring_chrome = true;
                    browser.set_account_sync_everything(true);
                    browser.save_profile();
                    // At once, not at the next look: bookmarks and extensions are waited for.
                    browser.sync_profile(false, window, cx);
                }
                if keep_copy {
                    browser.run_account_command(Command::StoreKeyCopy);
                } else {
                    browser.show_recovery_key(window, cx);
                }
            });
        })
        .detach();
    }

    /// After end-to-end encryption was turned on: the new recovery key, shown by the window in front.
    pub(in crate::window) fn show_new_recovery_key(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.is_window_active()
            && self
                .account
                .as_ref()
                .is_some_and(AccountService::take_recovery_prompt)
        {
            self.show_recovery_key(window, cx);
        }
    }

    /// Settings > Sid Account, where the sign-in and what follows it show. When this copy of Sid
    /// signs in with one provider and knows its account server, that sign-in starts at once, as
    /// Chrome's goes to Google; with Google and Microsoft both, the page offers the two. Not while
    /// a sign-in already waits there (for the new account's invite code, or for the account key).
    pub(crate) fn sign_in_to_sid(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_builtin("sid://settings/account", window, cx);
        let waiting = self.account.as_ref().is_some_and(|account| {
            let view = account.view();
            view.pending.is_some() || view.signup.is_some()
        });
        if waiting || self.signed_in_account().is_some() {
            return;
        }
        let server = sign_in_server(
            &self.profile.preferences.account.server,
            option_env!("SID_SERVER_URL"),
        );
        if let (Some(server), [provider]) = (server, Provider::offered().as_slice()) {
            self.account_google(
                GooglePurpose::SignIn,
                *provider,
                Some(server),
                String::new(),
                window,
                cx,
            );
        }
    }

    pub(super) fn show_recovery_key(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(account) = self.account.clone() {
            prompt_recovery(account, window, cx);
        }
    }
}

fn prompt_recovery(account: AccountService, window: &mut Window, cx: &mut Context<BrowserWindow>) {
    let Some(key) = account.recovery_key() else {
        return;
    };
    let t = crate::locale::t;
    let answer = window.prompt(
        PromptLevel::Warning,
        t("Save your recovery key"),
        Some(&key),
        &[t("Close"), t("Copy recovery key"), t("I saved it")],
        cx,
    );
    cx.spawn_in(window, async move |view, cx| match answer.await {
        Ok(1) => {
            let _ = view.update_in(cx, |_, window, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string((*key).clone()));
                prompt_recovery(account, window, cx);
            });
        }
        Ok(2) => account.saved_recovery_key(),
        _ => {}
    })
    .detach();
}

/// The account server a sign-in goes to: the profile's own, else the one this copy of Sid offers.
pub(super) fn sign_in_server(saved: &str, built_in: Option<&str>) -> Option<String> {
    server_address(if saved.is_empty() {
        built_in.unwrap_or_default()
    } else {
        saved
    })
}

#[cfg(test)]
mod tests {
    use super::sign_in_server;

    #[test]
    fn a_sign_in_goes_to_the_profiles_server_else_the_one_built_in() {
        let built_in = Some("https://browser.example.org/");
        assert_eq!(
            sign_in_server("", built_in).as_deref(),
            Some("https://browser.example.org")
        );
        assert_eq!(
            sign_in_server("https://own.example.org", built_in).as_deref(),
            Some("https://own.example.org")
        );
        assert_eq!(sign_in_server("", None), None);
        assert_eq!(sign_in_server("http://plain.example.org", built_in), None);
    }
}
