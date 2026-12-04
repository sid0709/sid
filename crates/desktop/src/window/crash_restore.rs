use browser_core::{Session, Tabs};
use gpui::{Context, PromptLevel, Window};

use super::BrowserWindow;
use crate::app;

impl BrowserWindow {
    /// After an abnormal exit, asks whether the windows and tabs of the last session come back.
    pub(crate) fn offer_restore(
        &mut self,
        sessions: Vec<Session>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let answer = window.prompt(
            PromptLevel::Info,
            "Sid did not close properly",
            Some("Restore the windows and tabs from your last session?"),
            &["Restore", "Don't Restore"],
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
