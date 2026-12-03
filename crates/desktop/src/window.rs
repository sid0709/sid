mod agent;
mod bookmarks;
mod engine;

mod navigation;
mod popup;

mod profile;
mod view;

pub(crate) use profile::{DIALS, initial_profile, initial_tabs};

use std::{path::PathBuf, time::Duration};

use browser_core::{NEW_TAB, PageMenu, Profile, Tabs};
use engine_cef::Engine;
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, SharedString, Timer, Window,
};

use agent_home::{AgentHome, LiveRequest};

use crate::{
    address_bar::AddressBar,
    app,
    chrome::{RailMotion, WORKSPACES, popup::Popup},
    sidebar::{Sidebar, agent::Run},
    viewport::ViewportState,
};

pub(crate) struct BrowserWindow {
    pub(crate) address: Entity<AddressBar>,
    pub(crate) home_search: Entity<AddressBar>,
    pub(crate) popup_input: Entity<AddressBar>,
    pub(crate) tabs: Tabs,
    pub(crate) profile: Profile,
    pub(crate) popup: Option<Popup>,
    pub(crate) popup_anchor: Option<gpui::Point<gpui::Pixels>>,
    pub(crate) page_menu: PageMenu,
    pub(crate) rail: RailMotion,
    pub(crate) start_spin: usize,
    pub(crate) start_customize: bool,
    pub(crate) clock: time::OffsetDateTime,
    pub(crate) profile_id: Option<u64>,
    profile_writer: Option<profile::ProfileWriter>,
    pub(crate) engine: Engine,
    pub(crate) viewport: ViewportState,
    pub(crate) sidebar: Sidebar,
    pub(crate) agent: Option<Entity<AgentHome>>,
    pub(crate) full_agent: bool,
    pub(crate) full_run: Option<Run>,
    pub(crate) page_focus: FocusHandle,
    pub(crate) error: Option<SharedString>,
    session_file: Option<PathBuf>,
    closing: bool,
    system_light: bool,
    internal_pages: crate::pages::Pages,
}

impl BrowserWindow {
    pub(crate) fn new(
        mut engine: Engine,
        tabs: Tabs,
        session_file: Option<PathBuf>,
        mut profile: Profile,
        profile_id: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let address = cx.new(|cx| AddressBar::new(cx, visible_address(&tabs)));
        let sidebar = Sidebar::new(cx);
        if profile.follow_system_theme {
            profile.light = light_appearance(window);
        }
        let internal_pages = crate::pages::Pages::new(&mut engine, &profile, profile_id.is_none());
        engine.set_site_preferences(&profile.site_preferences);
        let browser = Self {
            home_search: cx
                .new(|cx| AddressBar::with_placeholder(cx, "", "Search or enter an address")),
            popup_input: cx.new(|cx| AddressBar::with_placeholder(cx, "", "")),
            profile_writer: session_file
                .as_ref()
                .map(|file| profile::ProfileWriter::new(file.with_file_name("browser.json"))),
            profile,
            popup: None,
            popup_anchor: None,
            page_menu: PageMenu::default(),
            rail: RailMotion::default(),
            start_spin: 0,
            start_customize: false,
            clock: local_now(),
            profile_id,
            address,
            tabs,
            engine,
            session_file,
            closing: false,
            system_light: light_appearance(window),
            internal_pages,
            error: None,
            viewport: ViewportState::default(),
            sidebar,
            agent: None,
            full_agent: false,
            full_run: None,
            page_focus: cx.focus_handle(),
        };
        app::install_window_lifecycle(window, cx);
        cx.observe(&browser.popup_input, |view, _, cx| {
            if view.popup == Some(Popup::TabSearch) {
                cx.notify();
            }
        })
        .detach();
        #[cfg(target_os = "macos")]
        crate::icons::sync_dock_icon(window.appearance());
        cx.observe_window_appearance(window, |browser, window, cx| {
            #[cfg(target_os = "macos")]
            crate::icons::sync_dock_icon(window.appearance());
            browser.system_light = light_appearance(window);
            if browser.profile.follow_system_theme {
                browser.profile.light = browser.system_light;
                browser.publish_internal_pages(cx);
                browser.refresh_settings_page();
                cx.notify();
            }
        })
        .detach();
        for input in [
            &browser.address,
            &browser.home_search,
            &browser.popup_input,
            &browser.sidebar.input,
        ] {
            let focus = input.read(cx).focus_handle(cx);
            cx.on_focus(&focus, window, |browser, _, cx| {
                browser.engine.focus(false);
                cx.notify();
            })
            .detach();
            cx.on_blur(&focus, window, |_, _, cx| cx.notify()).detach();
        }
        cx.observe(&browser.sidebar.input, |_, _, cx| cx.notify())
            .detach();
        cx.spawn_in(window, async move |view, cx| {
            loop {
                Timer::after(Duration::from_secs(10)).await;
                if view
                    .update_in(cx, |browser, _, cx| {
                        browser.clock = local_now();
                        if browser.shows_start_page() {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        cx.spawn_in(window, async move |view, cx| {
            loop {
                Timer::after(Duration::from_millis(10)).await;
                if !matches!(
                    view.update_in(cx, |browser, window, cx| browser.poll(window, cx)),
                    Ok(true)
                ) {
                    break;
                }
            }
        })
        .detach();
        browser.publish_internal_pages(cx);
        window.focus(&browser.page_focus);
        browser
    }

    pub(crate) fn workspace_names(&self) -> impl Iterator<Item = &str> {
        WORKSPACES
            .iter()
            .map(|&(name, _, _)| name)
            .chain(self.profile.workspaces.iter().map(String::as_str))
    }

    pub(crate) fn shows_start_page(&self) -> bool {
        self.tabs.active().is_some_and(|tab| tab.address == NEW_TAB)
    }

    pub(crate) fn prepare_to_close(&mut self) {
        if !self.closing {
            self.closing = true;
            self.sidebar
                .stop(&mut self.engine, "Browser window closed.");
            if let Some(run) = self.full_run.take() {
                run.cleanup(&mut self.engine);
            }
            if let Some(file) = &self.session_file
                && let Err(error) = self.tabs.snapshot().save(file)
            {
                eprintln!("SID: could not save session: {error}");
            }
            for tab in self.tabs.iter() {
                self.engine.close(tab.id);
            }
        }
    }

    pub(crate) fn selection_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.start_customize = false;
        self.tabs.mark_viewed(self.clock.date().to_julian_day());
        self.sync_address(cx);
        self.refresh_selected(window, cx);
    }

    fn refresh_selected(&self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.address.read(cx).focus_handle(cx).is_focused(window) {
            self.sync_address(cx);
        }
        let title = self.tabs.active().map_or("Sid", |tab| tab.label());
        window.set_window_title(&format!("{title} — Sid"));
        cx.notify();
    }

    fn sync_address(&self, cx: &mut Context<Self>) {
        let address = visible_address(&self.tabs);
        self.address.update(cx, |view, cx| {
            if view.text() != address {
                view.set_text(address, cx);
            }
        });
    }

    pub(crate) fn save_profile(&self) {
        if let Some(writer) = &self.profile_writer {
            writer.save(&self.profile);
        }
    }

    pub(crate) fn profile_name(&self, cx: &gpui::App) -> SharedString {
        self.profile_id
            .and_then(|id| app::directory(cx).get(id))
            .map_or_else(|| "Guest".into(), |profile| profile.name.clone().into())
    }

    pub(crate) fn dismiss_popup(&mut self) {
        self.popup = None;
        self.popup_anchor = None;
        self.viewport.clear_overlay();
    }

    pub(crate) fn toggle_bookmark(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.active()
            && self.profile.toggle_bookmark(tab.label(), &tab.address)
        {
            self.save_profile();
            cx.notify();
        }
    }

    pub(crate) fn show_full_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop_agent("Stopped when leaving the browser.", cx);
        self.dismiss_popup();
        if self.agent.is_none() {
            let agent = cx.new(AgentHome::new);
            let browser = cx.weak_entity();
            agent.update(cx, |home, _| {
                home.enable_live_agent();
                home.on_show_browser(move |window, cx| {
                    let _ = browser.update(cx, |view, cx| view.show_browser(window, cx));
                });
            });
            cx.subscribe_in(
                &agent,
                window,
                |view, _, request: &LiveRequest, window, cx| {
                    view.handle_full_agent(request, window, cx);
                },
            )
            .detach();
            self.agent = Some(agent);
        }
        self.full_agent = true;
        window.focus(&self.page_focus);
        window.refresh();
        cx.notify();
    }

    pub(crate) fn show_browser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.full_agent = false;
        window.focus(&self.page_focus);
        window.refresh();
        cx.notify();
    }

    fn refresh_settings_page(&self) {
        if self
            .tabs
            .active()
            .is_some_and(|tab| tab.address.starts_with("sid://settings"))
        {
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
        self.internal_pages.publish(
            &self.profile,
            self.sidebar.open,
            &self.profile_name(cx),
            &path,
            self.system_light,
            &self.tabs,
        );
    }

    pub(crate) fn apply_internal_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(update) = self.internal_pages.take_update() else {
            return;
        };
        self.profile.follow_system_theme = update.follow_system_theme;
        self.profile.light = if update.follow_system_theme {
            self.system_light
        } else {
            update.light
        };
        self.profile.accent = update.accent;
        self.profile.show_home_button = update.show_home_button;
        self.profile.show_download_button = update.show_download_button;
        self.profile.agent_panel_left = update.agent_panel_left;
        self.profile.search_engine = update.search_engine;
        self.profile.restore_session = update.restore_session;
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
        self.sidebar.open = update.agent_open;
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
        cx.notify();
    }

    pub(crate) fn toggle_rail(&mut self, cx: &mut Context<Self>) {
        if self.profile.horizontal_tabs {
            self.profile.horizontal_tabs = false;
            self.profile.hide_tabs = false;
        } else {
            self.rail.begin(!self.profile.hide_tabs);
            self.profile.hide_tabs = !self.profile.hide_tabs;
        }
        self.dismiss_popup();
        self.save_profile();
        cx.notify();
    }
}

pub(crate) fn local_now() -> time::OffsetDateTime {
    time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc())
}

fn light_appearance(window: &Window) -> bool {
    matches!(
        window.appearance(),
        gpui::WindowAppearance::Light | gpui::WindowAppearance::VibrantLight
    )
}

fn visible_address(tabs: &Tabs) -> String {
    tabs.active()
        .map(|tab| tab.address.as_str())
        .filter(|address| *address != NEW_TAB)
        .unwrap_or_default()
        .into()
}
