use std::sync::Arc;

use gpui::{ClipboardItem, Context, PromptLevel, Window};

use crate::{
    app::account::{AccountService, Command},
    window::BrowserWindow,
};

impl BrowserWindow {
    pub(crate) fn signed_in_account(&self) -> Option<Arc<::account::Account>> {
        self.account.as_ref()?.signed_in_account()
    }

    pub(in crate::window) fn watch_account(&mut self, cx: &mut Context<Self>) {
        let Some(account) = self.account.as_ref() else { return };
        let revision = account.revision();
        if self.account_revision == revision {
            return;
        }
        self.account_revision = revision;
        self.internal_pages.set_account(Some(account.view()));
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
        let Some(account) = self.account.clone() else { return };
        let server = match &command {
            Command::Authenticate(details) if account.signed_in_account().is_none() => {
                Some(details.server.clone())
            }
            _ => None,
        };
        if account.send(command) {
            if let Some(server) = server {
                self.profile.preferences.account.server = server;
                self.save_profile();
            }
        } else {
            self.internal_pages.status("The account service is busy. Try again shortly.", true);
            self.refresh_settings_page();
        }
    }

    pub(super) fn show_recovery_key(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(account) = self.account.clone() {
            prompt_recovery(account, window, cx);
        }
    }
}

fn prompt_recovery(account: AccountService, window: &mut Window, cx: &mut Context<BrowserWindow>) {
    let Some(key) = account.recovery_key() else { return };
    let t = crate::locale::t;
    let answer = window.prompt(
        PromptLevel::Warning,
        t("Save your recovery key"),
        Some(&key),
        &[t("Close"), t("Copy recovery key"), t("I saved it")],
        cx,
    );
    cx.spawn_in(window, async move |view, cx| {
        let _ = view.update_in(cx, |_, _, _| ());
        match answer.await {
            Ok(1) => {
                let _ = view.update_in(cx, |_, window, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string((*key).clone()));
                    prompt_recovery(account, window, cx);
                });
            }
            Ok(2) => account.saved_recovery_key(),
            _ => {}
        }
    })
    .detach();
}
