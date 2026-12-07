use browser_core::{PermissionPrompt, TabId};
use gpui::{Context, PromptLevel, Window};

use crate::{
    locale::{is_korean, phrase, t},
    window::BrowserWindow,
};

impl BrowserWindow {
    pub(in crate::window) fn ask_site_permission(
        &self,
        tab: TabId,
        request: PermissionPrompt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.full_agent
            || !window.is_window_active()
            || self.tabs.active().is_none_or(|active| active.id != tab)
        {
            self.engine.answer_permission(tab, request.id, false);
            return;
        }
        let descriptions = request
            .descriptions
            .into_iter()
            .map(t)
            .collect::<Vec<_>>()
            .join(if is_korean() { " 및 " } else { " and " });
        let message = phrase("Allow {} to {}?", &[&request.origin, &descriptions]);
        let response = window.prompt(
            PromptLevel::Info,
            &message,
            None,
            &[t("Don’t allow"), t("Allow")],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            let allow = response.await == Ok(1);
            let _ = view.update_in(cx, |browser, _, _| {
                browser.engine.answer_permission(tab, request.id, allow);
            });
        })
        .detach();
    }

    pub(crate) fn request_quit(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        if !self.profile.preferences.warn_on_quit {
            crate::app::request_quit(cx);
            return;
        }
        let response = window.prompt(
            PromptLevel::Warning,
            t("Quit Sid?"),
            None,
            &[t("Cancel"), t("Quit")],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            if response.await == Ok(1) {
                let _ = view.update_in(cx, |_, _, cx| crate::app::request_quit(cx));
            }
        })
        .detach();
    }
}
