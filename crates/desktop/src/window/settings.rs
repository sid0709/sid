mod accessibility;
mod account;
mod account_google;
pub(super) mod account_tabs;
mod agent;
mod agent_files;
mod aliases;
mod chrome_along;
mod chrome_extension_data;
mod synced_extensions;
mod command_line;
mod connections;
mod folders;
mod ip_protection;
mod mcp_sign_in;
mod operations;
mod prompts;
mod services;
mod shields;
mod transfer;
mod update;
mod vault;
mod web_risk;

pub(super) use aliases::AliasSession;
pub(crate) use aliases::View as AliasView;
pub(super) use account_google::AccountGoogle;
pub(super) use connections::Connections;
pub(super) use mcp_sign_in::McpSignIn;
pub(super) use services::GoogleSignIn;
pub(super) use vault::VaultWatch;
mod private_data;

pub(crate) use private_data::{FillOffer, PasswordAction};

use gpui::{Context, Focusable as _, Window};

use super::BrowserWindow;

impl BrowserWindow {
    pub(super) fn refresh_settings_page(&self) {
        if self.tabs.active().is_some_and(|tab| {
            tab.address.starts_with("sid://settings")
                && !tab.address.starts_with("sid://settings/apply/")
        }) {
            self.command(browser_core::NavigationCommand::Reload);
        }
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn refresh_capture_settings(&self, cx: &gpui::App) {
        self.publish_internal_pages(cx);
        for tab in self
            .tabs
            .iter()
            .filter(|tab| tab.address.starts_with("sid://settings/"))
        {
            if let Some(browser_core::Route::Page(url)) = browser_core::route(&tab.address)
                && matches!(
                    url.path.split('/').next(),
                    Some("privacy" | "clearBrowserData")
                )
            {
                self.engine
                    .command(tab.id, browser_core::NavigationCommand::Reload);
            }
        }
    }

    pub(crate) fn publish_internal_pages(&self, cx: &gpui::App) {
        let path = self
            .session_file
            .as_ref()
            .and_then(|file| file.parent())
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| format!("{} session", self.profile_name(cx)));
        let runtime = cx.global::<crate::app::RuntimeSettings>();
        self.internal_pages.publish(
            &self.profile,
            self.sidebar.open,
            crate::pages::ProfileInfo {
                name: &self.profile_name(cx),
                path: &path,
                id: self.profile_id,
                profiles: crate::app::directory(cx).profiles(),
            },
            self.system_light,
            &self.tabs,
            (
                runtime.preferences().graphics_acceleration,
                runtime.requires_restart(),
            ),
            self.engine
                .can_set_secure_dns()
                .then(|| runtime.preferences().secure_dns),
            runtime.preferences(),
            runtime.policy().clone(),
            self.engine.energy_saver(),
        );
        self.internal_pages
            .set_shields(crate::app::shields::view(cx));
        self.internal_pages
            .set_history_index_size(self.history_index().map_or(0, |index| index.size()));
        self.internal_pages.set_account(
            self.account
                .as_ref()
                .map(crate::app::account::AccountService::view),
        );
        self.internal_pages
            .set_update(crate::app::updates::notice(cx));
        if !self.kind.is_private() {
            self.internal_pages
                .set_crash_reports(crate::app::crash_reports::view(cx));
            self.internal_pages.set_aliases(self.alias_view());
            self.internal_pages
                .set_ip_protection(self.ip_protection_view(cx));
        }
        // A private window adds nothing to the report and shows none.
        if let Some(profile) = self.profile_id.filter(|_| !self.kind.is_private()) {
            self.internal_pages
                .set_shield_report(crate::app::shields::report(cx, profile));
        }
        #[cfg(unix)]
        self.internal_pages
            .set_control(crate::app::control::view(cx));
        self.internal_pages.set_folder(self.keeping_folder());
    }

    pub(crate) fn apply_internal_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(mut update) = self.internal_pages.take_update() else {
            return;
        };
        if self.kind.is_private() {
            update.theme = browser_core::Theme::Dark;
            update.accent = None;
            update.agent_open = false;
            update.restore_session = false;
            update.preferences.theme_tint = None;
            update.preferences.search_suggestions = false;
            update.preferences.web.block_third_party_cookies = true;
            update.site.cookie_exceptions.clear();
        }
        let old_theme = self.profile.theme;
        self.profile.theme = update.theme;
        self.profile.accent = update.accent;
        self.profile.show_home_button = update.show_home_button;
        self.profile.show_download_button = update.show_download_button;
        self.profile.agent_panel_left = update.agent_panel_left;
        self.profile.search_engine = update.search_engine;
        self.profile.restore_session = update.restore_session;
        let rejected = self.engine.set_web_preferences(&update.preferences.web);
        self.engine
            .set_limits(&update.preferences.performance.limits());
        self.engine
            .set_download_preferences(&update.preferences.downloads);
        let history_exclusions_changed = self.profile.preferences.history_text.excluded_hosts
            != update.preferences.history_text.excluded_hosts;
        self.profile.preferences = update.preferences;
        if self.profile.site_preferences != update.site {
            self.engine.set_site_preferences(&update.site);
            self.profile.site_preferences = update.site;
        }
        self.profile.bookmark_bar = update.bookmark_bar;
        self.profile.show_full_urls = update.show_full_urls;
        self.profile.horizontal_tabs = update.horizontal_tabs;
        self.profile.hide_tabs = update.hide_tabs;
        self.profile.start_color = update.start_color;
        self.profile.start_clock = update.start_clock;
        self.profile.start_greeting = update.start_greeting;
        self.profile.start_shortcuts = update.start_shortcuts;
        if update.open_profiles {
            self.show_profile_picker(crate::profile_picker::PickerMode::List, window, cx);
        }
        let agent_changed = self.sidebar.open != update.agent_open;
        self.sidebar.set_open(update.agent_open);
        if agent_changed
            && !self.sidebar.open
            && self
                .sidebar
                .input
                .read(cx)
                .focus_handle(cx)
                .is_focused(window)
        {
            self.focus_page(window);
        }
        self.save_profile();
        if history_exclusions_changed {
            self.prune_history_index(true, cx);
        }
        self.publish_internal_pages(cx);
        if self.profile.theme != old_theme {
            self.engine.set_internal_appearance(self.is_light());
        }
        if !rejected.is_empty() {
            self.internal_pages.status(
                format!("Chromium could not apply {}.", rejected.join(", ")),
                true,
            );
        }
        self.run_settings_operations(update.operations, window, cx);
        cx.notify();
    }
}
