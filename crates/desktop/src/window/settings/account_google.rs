//! Settings > Sid Account with Google, on the window's side (`sid-server/docs/federated-sign-in.md`): the Google
//! sign-in in the system browser, whose ID token the account worker takes, and the prompts of a join that another
//! device asks this one for: the request, the code to compare, then Touch ID before the key is handed over.

use std::sync::{Arc, atomic::AtomicBool};

use account::{Account, AccountConfig, IdentityToken};
use gpui::{AppContext as _, Context, PromptLevel, Window};

use super::{GoogleSignIn, services::open_for_sign_in};
use crate::{
    app::account::{ApprovalView, Command, GooglePurpose, JoinView},
    locale::{phrase, t},
    services::google::IdentitySignIn,
    window::BrowserWindow,
};

/// The ID token of a Google sign-in for the account server at `server`, made for a fresh nonce of that server.
fn google_token(server: &str, cancelled: &AtomicBool) -> Result<IdentityToken, String> {
    let config = AccountConfig::new(server, "Sid", std::env::consts::OS);
    let nonce = Account::provider_nonce(&config)
        .map_err(|_| crate::locale::t("Sid couldn’t reach the account server.").to_owned())?;
    let sign_in = IdentitySignIn::begin(&nonce)?;
    open_for_sign_in(&sign_in.url)?;
    let id_token = sign_in.finish(cancelled)?;
    Ok(IdentityToken {
        provider: "google".into(),
        id_token: id_token.to_string(),
        nonce,
        code: None,
    })
}

/// Six digits as two groups of three.
fn spaced(code: &str) -> String {
    if code.len() == 6 && code.is_ascii() {
        format!("{} {}", &code[..3], &code[3..])
    } else {
        code.to_owned()
    }
}

impl BrowserWindow {
    pub(super) fn account_google(
        &mut self,
        purpose: GooglePurpose,
        server: Option<String>,
        device_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.account.clone() else {
            return;
        };
        if self.account_google.is_some() {
            return;
        }
        let Some(server) = server.or_else(|| Some(service.view().server).filter(|s| !s.is_empty()))
        else {
            self.internal_pages
                .status("Sid couldn’t reach the account server.", true);
            self.refresh_settings_page();
            return;
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        self.account_google = Some(GoogleSignIn::new(cancelled.clone()));
        self.internal_pages
            .status("Continue in your browser to sign in with Google.", false);
        self.refresh_settings_page();
        let (work, address) = (cancelled.clone(), server.clone());
        cx.spawn_in(window, async move |view, cx| {
            let result = cx
                .background_spawn(async move { google_token(&address, &work) })
                .await;
            let _ = view.update_in(cx, |browser, _, _| {
                if !browser
                    .account_google
                    .as_ref()
                    .is_some_and(|current| current.is(&cancelled))
                {
                    return;
                }
                browser.account_google = None;
                match result {
                    Ok(token) => {
                        let command = match purpose {
                            GooglePurpose::SignIn => Command::ProviderSignIn {
                                server,
                                device_name,
                                token,
                            },
                            GooglePurpose::StartOver => Command::StartOver(token),
                            GooglePurpose::Delete => Command::DeleteWithIdentity(token),
                            GooglePurpose::Link => Command::LinkIdentity(token),
                        };
                        browser
                            .internal_pages
                            .status("Signed in with Google. Finishing in Sid…", false);
                        browser.run_account_command(command);
                    }
                    Err(error) => browser.internal_pages.status(error, true),
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }

    /// Each poll: the next request or code no window has shown yet, in the window in front. When Sid is in the
    /// background, the system says a device asks, once.
    pub(in crate::window) fn poll_join_prompts(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.account.clone() else {
            return;
        };
        if !window.is_window_active() {
            if let Some(request) = service.take_join_notice() {
                crate::app::notifications::show(
                    "Sid",
                    t("A device wants to join your Sid account"),
                    &request.name,
                    Some("sid-join"),
                );
            }
            return;
        }
        if let Some(approval) = service.take_code_prompt() {
            self.prompt_code(approval, window, cx);
        } else if let Some(request) = service.take_join_prompt() {
            prompt_join(request, window, cx);
        } else if service.take_deletion_prompt().is_some() {
            self.prompt_deletion(window, cx);
        }
    }

    /// A deletion asked for on the website waits for this device: keep the account, or delete it after Touch ID.
    pub(super) fn prompt_deletion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let answer = window.prompt(
            PromptLevel::Critical,
            t("Delete your Sid account?"),
            Some(t("Someone signed in with your Google account on the website and asked to delete this Sid account and everything synced to it. If it was not you, keep the account and secure your Google account.")),
            &[t("Keep account"), t("Not now"), t("Delete account")],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            let command = match answer.await {
                Ok(0) => Command::CancelDeletion,
                Ok(2) => match crate::private_data::confirm_account_deletion().await {
                    Ok(()) => Command::ConfirmDeletion,
                    Err(message) => {
                        let _ = view.update(cx, |browser, _| {
                            browser.internal_pages.status(message, true);
                            browser.refresh_settings_page();
                        });
                        return;
                    }
                },
                _ => return,
            };
            let _ = view.update(cx, |browser, _| browser.run_account_command(command));
        })
        .detach();
    }

    /// Settings' "Compare codes…": shows the code of this device's answer again.
    pub(super) fn approve_join_again(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.account.clone() else {
            return;
        };
        match service
            .view()
            .approval
            .filter(|approval| approval.id == id && approval.code.is_some())
        {
            Some(approval) => self.prompt_code(approval, window, cx),
            None => self.run_account_command(Command::OpenJoin(id.to_owned())),
        }
    }

    fn prompt_code(&mut self, approval: ApprovalView, window: &mut Window, cx: &mut Context<Self>) {
        let code = spaced(approval.code.as_deref().unwrap_or_default());
        let title = phrase("Does {} show {}?", &[&approval.name, &code]);
        let detail = t(
            "Approve only if the other device shows the same code. If the codes differ, someone else may be trying to get in: deny.",
        );
        let answer = window.prompt(
            PromptLevel::Critical,
            &title,
            Some(detail),
            &[
                t("Cancel"),
                t("Codes differ — deny"),
                t("Codes match — approve"),
            ],
            cx,
        );
        let id = approval.id;
        cx.spawn_in(window, async move |view, cx| {
            let command = match answer.await {
                Ok(1) => Command::DenyJoin(id),
                Ok(2) => match crate::private_data::confirm_device_approval().await {
                    Ok(()) => Command::GrantJoin(id),
                    Err(message) => {
                        let _ = view.update(cx, |browser, _| {
                            browser.internal_pages.status(message, true);
                            browser.refresh_settings_page();
                        });
                        return;
                    }
                },
                _ => return,
            };
            let _ = view.update(cx, |browser, _| browser.run_account_command(command));
        })
        .detach();
    }
}

fn prompt_join(request: JoinView, window: &mut Window, cx: &mut Context<BrowserWindow>) {
    let detail = phrase(
        "{} ({}) asks for your Sid account’s key. Continue only if it is your device and you just signed in on it with Google.",
        &[&request.name, &request.platform],
    );
    let answer = window.prompt(
        PromptLevel::Warning,
        t("A device wants to join your Sid account"),
        Some(&detail),
        &[t("Not now"), t("Deny"), t("Show code")],
        cx,
    );
    let id = request.id;
    cx.spawn_in(window, async move |view, cx| {
        let command = match answer.await {
            Ok(1) => Command::DenyJoin(id),
            Ok(2) => Command::OpenJoin(id),
            _ => return,
        };
        let _ = view.update(cx, |browser, _| browser.run_account_command(command));
    })
    .detach();
}
