use gpui::{Context, Window};

use super::BrowserWindow;

impl BrowserWindow {
    pub(super) fn is_light(&self) -> bool {
        self.profile.theme.is_light(self.system_light)
    }

    pub(super) fn system_appearance_changed(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        #[cfg(target_os = "macos")]
        crate::icons::sync_dock_icon(window.appearance());

        let was_light = self.is_light();
        self.system_light = crate::appearance::system_is_light(window);
        self.publish_internal_pages(cx);
        if self.is_light() != was_light {
            self.engine.set_internal_appearance(self.is_light());
            cx.notify();
        }
    }
}
