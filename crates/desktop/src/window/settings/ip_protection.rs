use gpui::App;

use crate::{
    app::ip_protection::{self, Action, View},
    window::BrowserWindow,
};

impl BrowserWindow {
    pub(super) fn ip_protection_view(&self, cx: &App) -> View {
        let Some(profile) = self.profile_id else {
            return View::default();
        };
        ip_protection::view(profile, self.signed_in_account().is_some(), cx)
    }

    pub(crate) fn refresh_ip_protection(&self, cx: &App) {
        if self.kind.is_private() {
            return;
        }
        self.internal_pages
            .set_ip_protection(self.ip_protection_view(cx));
        if self
            .tabs
            .active()
            .is_some_and(|tab| tab.address.starts_with("sid://settings/privacy"))
        {
            self.refresh_settings_page();
        }
    }

    pub(super) fn run_ip_protection(&self, action: Action, cx: &mut App) {
        let Some(profile) = self.profile_id else {
            return;
        };
        let account = self.signed_in_account();
        if let Err(error) = ip_protection::change(profile, account.as_ref(), action, cx) {
            self.internal_pages.status(error, true);
        }
        self.refresh_ip_protection(cx);
    }
}
