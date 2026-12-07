use std::io;

use browser_core::site_origin;
use gpui::{Context, PromptLevel, Window};

use crate::app::{self, WindowProfile};

use super::BrowserWindow;

const ZOOM_STEPS: &[u16] = &[
    25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500,
];

impl BrowserWindow {
    /// Shares the active web page through the system's share UI.
    pub(crate) fn share_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.account_available()
            && self
                .tabs
                .active()
                .is_some_and(|tab| crate::app::account::sync::web_url(&tab.address))
        {
            self.show_context(
                crate::chrome::popup::Popup::Share,
                window.mouse_position(),
                window,
                cx,
            );
        } else {
            self.share_page_with_system(window, cx);
        }
    }

    pub(crate) fn share_page_with_system(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (address, title) = self
            .tabs
            .active()
            .map(|tab| (tab.address.clone(), tab.title.clone()))
            .unwrap_or_default();
        let result = if address.starts_with("http://") || address.starts_with("https://") {
            app::share::show(window, &title, &address, cx)
        } else {
            Err(io::Error::other(crate::locale::t(
                "Only web pages can be shared.",
            )))
        };
        if let Err(error) = result {
            drop(window.prompt(
                PromptLevel::Warning,
                crate::locale::t("Could not share this page"),
                Some(&error.to_string()),
                &[crate::locale::t("OK")],
                cx,
            ));
        }
    }

    pub(crate) fn open_new_window(
        &mut self,
        kind: WindowProfile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_popup(window, cx);
        if let Err(error) = app::new_browser_window(kind, cx) {
            drop(window.prompt(
                PromptLevel::Warning,
                crate::locale::t("Could not open a browser window"),
                Some(&error.to_string()),
                &[crate::locale::t("OK")],
                cx,
            ));
        }
    }

    fn zoom_origin(&self) -> Option<String> {
        let address = &self.tabs.active()?.address;
        address
            .contains("://")
            .then(|| site_origin(address))
            .flatten()
    }

    pub(crate) fn page_zoom(&self) -> Option<u16> {
        let zoom = &self.profile.preferences.web;
        Some(
            zoom.site_zoom
                .get(&self.zoom_origin()?)
                .copied()
                .unwrap_or(zoom.zoom),
        )
    }

    pub(crate) fn change_zoom(&mut self, direction: Option<bool>, cx: &mut Context<Self>) {
        let (Some(origin), Some(current)) = (self.zoom_origin(), self.page_zoom()) else {
            return;
        };
        let zoom = &mut self.profile.preferences.web;
        let target = match direction {
            Some(true) => ZOOM_STEPS.iter().copied().find(|step| *step > current),
            Some(false) => ZOOM_STEPS
                .iter()
                .rev()
                .copied()
                .find(|step| *step < current),
            None => Some(zoom.zoom),
        };
        if let Some(target) = target {
            if target == zoom.zoom {
                zoom.site_zoom.remove(&origin);
            } else {
                zoom.site_zoom.insert(origin, target);
            }
            self.engine.set_web_preferences(zoom);
            self.save_profile();
            cx.notify();
        }
    }
}
