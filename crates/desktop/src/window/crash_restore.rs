use browser_core::{Session, Tabs};
use gpui::{Context, PromptLevel, Window};

use super::BrowserWindow;
use crate::{app, locale::t};

impl BrowserWindow {
    pub(crate) fn offer_crash_report(&self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::{
            app::crash_reports::{self, Action, Consent},
            locale::t,
        };

        let answer = window.prompt(
            PromptLevel::Warning,
            t("Sid quit unexpectedly. Send a crash report?"),
            Some(t(crash_reports::contents())),
            &[
                t("Don’t send"),
                t("Send once"),
                t("Always send"),
                t("Never send"),
            ],
            cx,
        );
        cx.spawn(async move |view, cx| {
            let action = match answer.await {
                Ok(0) => Some(Action::Discard),
                Ok(1) => Some(Action::Send),
                Ok(2) => Some(Action::Consent(Consent::Always)),
                Ok(3) => Some(Action::Consent(Consent::Never)),
                _ => None,
            };
            if let Ok(Err(error)) = cx.update(|cx| crash_reports::prompted(action, cx)) {
                let _ = view.update(cx, |browser, cx| {
                    browser.internal_pages.status(error, true);
                    browser.publish_crash_reports(cx);
                });
            }
        })
        .detach();
    }

    pub(crate) fn publish_crash_reports(&self, cx: &gpui::App) {
        if self.kind.is_private() {
            return;
        }
        self.internal_pages
            .set_crash_reports(app::crash_reports::view(cx));
        if self
            .tabs
            .active()
            .is_some_and(|tab| tab.address.starts_with("sid://settings/privacy"))
        {
            self.refresh_settings_page();
        }
    }

    /// After an abnormal exit, asks whether the windows and tabs of the last session come back.
    pub(crate) fn offer_restore(
        &mut self,
        sessions: Vec<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let answer = window.prompt(
            PromptLevel::Info,
            t("Sid did not close properly"),
            Some(t("Restore the windows and tabs from your last session?")),
            &[t("Restore"), t("Don’t restore")],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            if let Ok(0) = answer.await {
                let _ = view.update_in(cx, |browser, window, cx| {
                    browser.restore_sessions(sessions, window, cx)
                });
            }
        })
        .detach();
    }

    /// Opens each window of the last session, then closes this one, which holds only the start
    /// tabs it opened with while the question was open.
    fn restore_sessions(
        &mut self,
        sessions: Vec<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kind = self.kind;
        for session in sessions {
            if let Err(error) = app::open_window_with_tabs(kind, Tabs::restore(session), cx) {
                eprintln!("Sid: could not restore a browser window: {error}");
            }
        }
        self.prepare_to_close(false);
        window.remove_window();
    }
}
