use browser_core::{PermissionPrompt, SitePermission, TabId};
use gpui::{Context, PromptLevel, Window};

use crate::{
    app::{permission_guide, system_pane::SystemPane},
    locale::{is_korean, phrase, t},
    window::BrowserWindow,
};

/// The system's lists that `permissions` need Sid to be in: the camera's and the microphone's.
fn devices(permissions: &[SitePermission]) -> Vec<SystemPane> {
    permissions
        .iter()
        .filter_map(|permission| match permission {
            SitePermission::Camera => Some(SystemPane::Camera),
            SitePermission::Microphone => Some(SystemPane::Microphone),
            _ => None,
        })
        .collect()
}

impl BrowserWindow {
    pub(in crate::window) fn ask_site_permission(
        &self,
        tab: TabId,
        request: PermissionPrompt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The person is in Sid when Sid's window has the keyboard, or when the page does: a page
        // of Chrome style is a window of its own over Sid's, and the click on a site's own button
        // for the camera and microphone (Meet's "Use microphone and camera") is made in it, so
        // Sid's window is not the key window when the request comes.
        let refusal = if self.full_agent {
            Some("the agent is working")
        } else if !(window.is_window_active() || self.engine.page_has_keyboard()) {
            Some("Sid does not have the keyboard")
        } else if self.tabs.active().is_none_or(|active| active.id != tab) {
            Some("the tab is not the one shown")
        } else {
            None
        };
        if let Some(refusal) = refusal {
            engine_cef::diagnostic("permission", &format!("refused without asking: {refusal}"));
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
        let PermissionPrompt {
            id,
            origin,
            permissions,
            ..
        } = request;
        cx.spawn_in(window, async move |view, cx| {
            let allow = response.await == Ok(1);
            let _ = view.update_in(cx, |browser, _, cx| {
                browser.engine.answer_permission(tab, id, allow);
                // What was allowed is kept, so the site's panel lists it and the person can take it
                // back there. What was turned down is asked again, as it is not a decision for good.
                if allow {
                    browser.remember_allowed(&origin, &permissions, cx);
                    // The site may use the camera or the microphone now, but macOS may keep it from Sid: then
                    // System Settings opens at the list, with the card under it that points at Sid's switch.
                    permission_guide::guide_denied(&devices(&permissions), cx);
                }
            });
        })
        .detach();
    }

    pub(crate) fn request_quit(&self, window: &mut Window, cx: &mut Context<Self>) {
        cx.stop_propagation();
        // ⌘Q held to quit (macOS): the hold is the question, so none is asked after it.
        if crate::app::hold_quit::take(!self.profile.preferences.quit_at_once, cx) {
            return;
        }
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
