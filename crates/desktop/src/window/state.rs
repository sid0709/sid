use super::*;

impl BrowserWindow {
    /// The names of the workspaces, Main's first: the one the person gave it, or its own.
    pub(crate) fn workspace_names(&self) -> impl Iterator<Item = &str> {
        let main = Some(self.profile.main_name.as_str())
            .filter(|name| !name.is_empty())
            .unwrap_or(MAIN_WORKSPACE);
        std::iter::once(main).chain(self.profile.workspaces.iter().map(String::as_str))
    }

    pub(crate) fn favicon(
        &self,
        tab: &browser_core::Tab,
    ) -> Option<std::sync::Arc<gpui::RenderImage>> {
        self.favicons.get(tab)
    }

    pub(crate) fn shows_download_button(&self) -> bool {
        self.profile.show_download_button || self.recent_downloads
    }

    pub(crate) fn shows_start_page(&self) -> bool {
        self.tabs.active().is_some_and(|tab| tab.address == NEW_TAB)
    }

    pub(crate) fn prepare_to_close(&mut self, quitting: bool, cx: &mut gpui::App) {
        if !self.closing {
            self.closing = true;
            self.sidebar.cancel_voice();
            self.sidebar
                .stop_all(&mut self.engine, &mut self.tabs, "Browser window closed.");
            self.runs.stop(&mut self.engine, &mut self.tabs);
            self.stop_scheduled_on_close(cx);
            self.sidebar.forget_files();
            // A web app's window is not one the profile restores.
            if !self.kind.is_private()
                && self.web_app.is_none()
                && let Some(disk) = &self.disk
            {
                disk.close(self.tabs.snapshot(), quitting);
            }
            self.engine.close_all();
        }
    }

    pub(crate) fn selection_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The page of the tab now in front goes there at once, not when the next tick is due.
        bell::ring();
        // The agent panel shows the chat of the tab now in front.
        self.follow_active_chat(cx);
        self.hide_tab_preview(cx);
        self.hide_find();
        self.start_customize = false;
        self.tabs.mark_viewed(self.clock.date().to_julian_day());
        if let Some(tab) = self.tabs.active()
            && tab.renderer_exit == Some(browser_core::RendererExit::MemoryEviction)
        {
            self.reload_terminated_renderer(tab.id);
        }
        self.sync_address(cx);
        self.refresh_selected(window, cx);
    }

    pub(super) fn refresh_selected(&self, window: &mut Window, cx: &mut Context<Self>) {
        // A web app's window is named for the app.
        if let Some(app) = &self.web_app {
            window.set_window_title(&app.name);
            cx.notify();
            return;
        }
        if !self.address.read(cx).focus_handle(cx).is_focused(window) {
            self.sync_address(cx);
        }
        let app = match self.kind {
            app::WindowProfile::Regular(_) => "Sid",
            app::WindowProfile::Guest => "Sid Guest",
            app::WindowProfile::Incognito(_) => "Sid Incognito",
            app::WindowProfile::Tor => "Sid Tor",
        };
        window.set_window_title(&format!("{} — {app}", self.list_title()));
        cx.notify();
    }

    /// What the window is called where Sid lists its windows (the Dock's menu), and its title
    /// before Sid's name: a web app's name, the name the person gave the window, else the title
    /// of its tab.
    pub(crate) fn list_title(&self) -> String {
        if let Some(app) = &self.web_app {
            return app.name.clone();
        }
        let name = self.tabs.window_name();
        if !name.is_empty() {
            return name.to_owned();
        }
        if self.shows_start_page() && self.kind.is_private() {
            "Start Page".to_owned()
        } else {
            self.tabs
                .active()
                .map_or("Sid", |tab| tab.label())
                .to_owned()
        }
    }

    pub(super) fn sync_address(&self, cx: &mut Context<Self>) {
        let address = visible_address(&self.tabs);
        self.address.update(cx, |view, cx| {
            if view.text() != address {
                view.set_text(address, cx);
            }
        });
    }

    pub(crate) fn profile_name(&self, cx: &gpui::App) -> SharedString {
        self.profile_id
            .and_then(|id| app::directory(cx).get(id))
            .map_or_else(
                || match self.kind {
                    app::WindowProfile::Incognito(_) => "Incognito".into(),
                    app::WindowProfile::Tor => "Tor".into(),
                    _ => "Guest".into(),
                },
                |profile| profile.name.clone().into(),
            )
    }

    /// Whether the window offers AI features: not in a private window, and not when the
    /// profile turned them off.
    /// Whether a question asked from any app may go to this window's agent panel: a regular window
    /// that uses AI, not one that closes (`app::ask_anywhere`).
    pub(crate) fn takes_questions_from_anywhere(&self) -> bool {
        !self.kind.is_private() && self.web_app.is_none() && !self.closing && self.uses_ai()
    }

    pub(crate) fn uses_ai(&self) -> bool {
        !self.kind.is_private()
            && !self.profile.preferences.ai_off
            && app::policy::current().ai_features_enabled != Some(false)
    }

    /// Whether the window's profile goes out through a proxy, private windows of it
    /// included: what the app itself would ask about the person's browsing is then not
    /// asked, as it would not take the proxy.
    pub(crate) fn uses_proxy(&self, cx: &gpui::App) -> bool {
        // A Tor window goes out through Tor, and the app asks nothing about it on its own.
        matches!(self.kind, app::WindowProfile::Tor)
            || self
                .kind
                .source_id()
                .and_then(|id| app::directory(cx).get(id))
                .is_some_and(|profile| profile.proxy.is_some())
    }

    /// The way out of the app's own requests about this window's browsing: the one its
    /// pages take.
    pub(crate) fn network_route(&self, cx: &gpui::App) -> app::proxy::AppRoute {
        // What the app would ask for a Tor window it would ask from this computer, not through
        // Tor: so it asks nothing.
        if matches!(self.kind, app::WindowProfile::Tor) {
            return app::proxy::AppRoute::Closed;
        }
        app::proxy::route(self.kind.source_id(), self.kind.is_private(), cx)
    }

    pub(crate) fn dismiss_popup(&mut self) {
        // The command bar's list goes with it, and the answer of the search engine that may be
        // coming for it.
        if self.popup == Some(Popup::CommandBar) {
            self.forget_suggestions();
        }
        // A name typed in the list of workspaces goes with the list.
        if self
            .workspace_edit
            .is_some_and(|edit| edit.place == workspace_name::NamePlace::Manager)
        {
            self.workspace_edit = None;
        }
        self.popup = None;
        self.site_page = SitePage::default();
        self.lasso_selection = None;
        self.context_submenu = None;
        self.popup_anchor = None;
        self.viewport.clear_overlay();
    }

    pub(crate) fn toggle_bookmark(&mut self, cx: &mut Context<Self>) {
        if !self.kind.is_private()
            && let Some(tab) = self.tabs.active()
            && self.profile.toggle_bookmark(tab.label(), &tab.address)
        {
            self.save_profile();
            cx.notify();
        }
    }
}

// The person's clock (the UTC offset Sid reads once at its start, and the time on it) lives in the harness now,
// beside the agent's clock tool (docs/agent-core.md H2.2).
pub(crate) use sid_harness::tools::clock::{local_now, set_local_offset};

pub(super) fn visible_address(tabs: &Tabs) -> String {
    tabs.active()
        .map(|tab| tab.address.as_str())
        .filter(|address| *address != NEW_TAB)
        .unwrap_or_default()
        .into()
}

impl BrowserWindow {
    /// The bar that says another program is using Sid, where it can be.
    pub(super) fn control_bar_shown(
        &self,
        palette: crate::lively::Palette,
        cx: &gpui::Context<Self>,
    ) -> Option<gpui::Div> {
        #[cfg(unix)]
        {
            self.control_bar(palette, cx)
        }
        #[cfg(not(unix))]
        {
            let _ = (palette, cx);
            None
        }
    }
}
