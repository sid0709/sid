use gpui::Context;

use super::BrowserWindow;

impl BrowserWindow {
    pub(crate) fn toggle_caret_browsing(&mut self, cx: &mut Context<Self>) {
        let mut web = self.profile.preferences.web.clone();
        web.caret_browsing = !web.caret_browsing;
        if !self
            .engine
            .set_web_preferences(&web)
            .contains(&"caret browsing")
        {
            self.profile.preferences.web = web;
            self.save_profile();
            self.publish_internal_pages(cx);
            self.refresh_settings_page();
        }
    }
}
