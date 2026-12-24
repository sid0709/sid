//! Settings > Sid Account with Google or Microsoft, on the window's side (`sid-server/docs/federated-sign-in.md`): the
//! provider's sign-in in a tab of this window, as Chrome signs in to Google in a tab of its own (not in another
//! browser), whose ID token the account worker takes, and the prompts of a join that another device asks this one
//! for: the request, the code to compare, then Touch ID before the key is handed over.

use std::sync::{Arc, atomic::AtomicBool};

use account::{Account, AccountConfig, IdentityToken};
use browser_core::TabId;
use gpui::{AppContext as _, Context, PromptLevel, Window};

use super::GoogleSignIn;
use crate::{
    app::account::{ApprovalView, Command, GooglePurpose, JoinView},
    locale::{phrase, t},
    services::sign_in::{IdentitySignIn, Provider},
    window::BrowserWindow,
};

/// A Google or Microsoft sign-in for the Sid account, and the tab of this window that shows the provider's page once
/// it is open.
pub(in crate::window) struct AccountGoogle {
    sign_in: GoogleSignIn,
    tab: Option<TabId>,
}

/// What asking to sign in does while a sign-in already waits.
#[derive(Debug, PartialEq)]
enum Again {
    /// The provider's page is still on its way.
    Wait,
    /// The sign-in waits in this tab: show it again.
    Show(TabId),
    /// Its tab was closed: that sign-in is given up and a new one starts.
    StartOver,
}

fn again(tab: Option<TabId>, is_open: impl Fn(TabId) -> bool) -> Again {
    match tab {
        None => Again::Wait,
        Some(tab) if is_open(tab) => Again::Show(tab),
        Some(_) => Again::StartOver,
    }
}

/// The account server's fresh nonce, and a sign-in with `provider` made for it whose page is ready to open.
fn prepare(server: &str, provider: Provider) -> Result<(String, IdentitySignIn), String> {
    let config = AccountConfig::new(server, "Sid", std::env::consts::OS);
    let nonce = Account::provider_nonce(&config)
        .map_err(|_| crate::locale::t("Sid couldn’t reach the account server.").to_owned())?;
    let sign_in = IdentitySignIn::begin(provider, &nonce)?;
    Ok((nonce, sign_in))
}

/// The provider's answer to `sign_in`, as the ID token the account server takes with its `nonce`, and the account's
/// picture for the profile.
fn token(
    nonce: String,
    provider: Provider,
    sign_in: IdentitySignIn,
    cancelled: &AtomicBool,
) -> Result<(IdentityToken, Option<String>), String> {
    let signed_in = sign_in.finish(cancelled)?;
    let token = IdentityToken {
        provider: provider.name().into(),
        id_token: signed_in.id_token.to_string(),
        nonce,
        code: None,
    };
    Ok((token, signed_in.picture))
}

/// What the page says while the provider's tab is open, and once its token came back.
fn statuses(provider: Provider) -> (&'static str, &'static str) {
    match provider {
        Provider::Google => (
            "Continue in the new tab to sign in with Google.",
            "Signed in with Google. Finishing in Sid…",
        ),
        Provider::Microsoft => (
            "Continue in the new tab to sign in with Microsoft.",
            "Signed in with Microsoft. Finishing in Sid…",
        ),
    }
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
        provider: Provider,
        server: Option<String>,
        device_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(service) = self.account.clone() else {
            return;
        };
        if let Some(waiting) = self.account_google.as_ref().map(|current| current.tab) {
            match again(waiting, |tab| self.has_tab(tab)) {
                Again::Wait => return,
                Again::Show(tab) => {
                    self.activate(tab, window, cx);
                    return;
                }
                Again::StartOver => self.account_google = None,
            }
        }
        // A sign-in names its server. Starting over or deleting goes to the signed-in account's server, or, while this
        // computer still waits for the account key (no account yet), to the one its sign-in used: the profile's own,
        // else the one this copy of Sid offers.
        let Some(server) = server
            .or_else(|| Some(service.view().server).filter(|s| !s.is_empty()))
            .or_else(|| {
                super::account::sign_in_server(
                    &self.profile.preferences.account.server,
                    option_env!("SID_SERVER_URL"),
                )
            })
        else {
            self.internal_pages
                .status("Sid couldn’t reach the account server.", true);
            self.refresh_settings_page();
            return;
        };
        let cancelled = Arc::new(AtomicBool::new(false));
        self.account_google = Some(AccountGoogle {
            sign_in: GoogleSignIn::new(cancelled.clone()),
            tab: None,
        });
        let (opening, finishing) = statuses(provider);
        self.internal_pages.status(opening, false);
        self.refresh_settings_page();
        let (work, address) = (cancelled.clone(), server.clone());
        cx.spawn_in(window, async move |view, cx| {
            let prepared = cx
                .background_spawn(async move { prepare(&address, provider) })
                .await;
            let opened = view.update_in(cx, |browser, window, cx| {
                browser.open_account_google(&cancelled, prepared, window, cx)
            });
            let Ok(Some((nonce, sign_in))) = opened else {
                return;
            };
            let result = cx
                .background_spawn(async move { token(nonce, provider, sign_in, &work) })
                .await;
            let _ = view.update_in(cx, |browser, window, cx| {
                if !browser.end_account_google(&cancelled, window, cx) {
                    return;
                }
                match result {
                    Ok((token, picture)) => {
                        // Signing in, or adding this provider, makes its account the profile's picture.
                        if matches!(purpose, GooglePurpose::SignIn | GooglePurpose::Link) {
                            browser.account_picture.wait(picture);
                        }
                        let command = match purpose {
                            GooglePurpose::SignIn => Command::ProviderSignIn {
                                server,
                                device_name,
                                token,
                            },
                            GooglePurpose::StartOver => Command::StartOver(token),
                            GooglePurpose::Delete => Command::DeleteWithIdentity(token),
                            GooglePurpose::Link => Command::LinkIdentity(token),
                            GooglePurpose::EndToEnd => Command::TurnOnEndToEnd(token),
                        };
                        browser.internal_pages.status(finishing, false);
                        browser.run_account_command(command);
                    }
                    Err(error) => browser.internal_pages.status(error, true),
                }
                browser.refresh_settings_page();
            });
        })
        .detach();
    }

    /// Opens the provider's page of the sign-in made with `cancelled` in a new tab in front, if that sign-in is still this
    /// window's, and gives back what waits for Google's answer; says what went wrong if it could not be made ready.
    fn open_account_google(
        &mut self,
        cancelled: &Arc<AtomicBool>,
        prepared: Result<(String, IdentitySignIn), String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(String, IdentitySignIn)> {
        if !self.is_account_google(cancelled) {
            return None;
        }
        match prepared {
            Ok((nonce, sign_in)) => {
                self.dismiss_popup();
                let tab = self.tabs.open(sign_in.url().to_owned());
                self.selection_changed(window, cx);
                self.focus_page(window);
                cx.notify();
                if let Some(current) = self.account_google.as_mut() {
                    current.tab = Some(tab);
                }
                Some((nonce, sign_in))
            }
            Err(error) => {
                self.account_google = None;
                self.internal_pages.status(error, true);
                self.refresh_settings_page();
                None
            }
        }
    }

    /// The end of the sign-in made with `cancelled`, if it is still this window's: its tab closes, as Chrome closes
    /// its sign-in tab, and Settings > Sid Account comes back to say how it went. False when another took its place.
    fn end_account_google(
        &mut self,
        cancelled: &Arc<AtomicBool>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.is_account_google(cancelled) {
            return false;
        }
        if let Some(tab) = self.account_google.take().and_then(|current| current.tab)
            && self.has_tab(tab)
        {
            self.close(tab, window, cx);
            self.open_builtin("sid://settings/account", window, cx);
        }
        true
    }

    /// Each poll: closing the tab of a sign-in gives that sign-in up, as closing Chrome's sign-in tab does.
    pub(in crate::window) fn watch_account_google_tab(&mut self) {
        let closed = self
            .account_google
            .as_ref()
            .and_then(|current| current.tab)
            .is_some_and(|tab| !self.has_tab(tab));
        if closed {
            self.account_google = None;
            self.internal_pages.status("Sign-in canceled.", false);
            self.refresh_settings_page();
        }
    }

    fn is_account_google(&self, cancelled: &Arc<AtomicBool>) -> bool {
        self.account_google
            .as_ref()
            .is_some_and(|current| current.sign_in.is(cancelled))
    }

    fn has_tab(&self, id: TabId) -> bool {
        self.tabs.iter().any(|tab| tab.id == id)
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
        "{} ({}) asks for your Sid account’s key. Continue only if it is your device and you just signed in on it.",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_provider_has_its_own_words_in_both_languages() {
        for provider in Provider::ALL {
            let (opening, finishing) = statuses(provider);
            let name = match provider {
                Provider::Google => "Google",
                Provider::Microsoft => "Microsoft",
            };
            assert!(opening.contains(name) && finishing.contains(name));
            for words in [opening, finishing] {
                let (_, missing) = crate::locale::testing::drawn_in(true, || t(words).to_owned());
                assert!(missing.is_empty(), "missing Korean for {missing:?}");
            }
        }
    }

    #[test]
    fn asking_again_shows_the_waiting_tab_and_starts_over_once_it_is_closed() {
        let mut tabs = browser_core::Tabs::default();
        let google = tabs.open("https://accounts.google.com/".into());
        assert_eq!(again(None, |_| true), Again::Wait);
        assert_eq!(
            again(Some(google), |tab| tab == google),
            Again::Show(google)
        );
        assert_eq!(again(Some(google), |_| false), Again::StartOver);
    }
}
