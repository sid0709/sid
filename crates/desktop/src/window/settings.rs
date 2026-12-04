mod agent_files;
mod command_line;
mod credentials;
mod folders;
mod operations;
mod prompts;
mod services;
mod shields;
mod transfer;
mod update;

pub(super) use services::GoogleSignIn;
mod private_data;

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

    pub(crate) fn publish_internal_pages(&self, cx: &gpui::App) {
        let path = self
            .session_file
            .as_ref()
            .and_then(|file| file.parent())
            .map(|path| path.display().to_string())
            .unwrap_or_else(|| "Guest session".into());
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
            runtime.preferences().exclude_from_capture,
        );
    }

    pub(crate) fn apply_internal_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(update) = self.internal_pages.take_update() else {
            return;
        };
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
            .set_download_preferences(&update.preferences.downloads);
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
        if update.clear_history {
            self.profile.history.clear();
        }
        if update.open_profiles {
            self.show_profile_picker(crate::profile_picker::PickerMode::List, window, cx);
        }
        if update.reveal_agent_config {
            self.reveal_agent_settings(cx);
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
