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

use agent_home::AgentHome;

use crate::{
    address_bar::AddressBar,
    app,
    chrome::{RailMotion, WORKSPACES, popup::Popup},
    sidebar::Sidebar,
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
    pub(crate) page_focus: FocusHandle,
    pub(crate) error: Option<SharedString>,
    session_file: Option<PathBuf>,
    closing: bool,
}

impl BrowserWindow {
    pub(crate) fn new(
        engine: Engine,
        tabs: Tabs,
        session_file: Option<PathBuf>,
        profile: Profile,
        profile_id: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let address = cx.new(|cx| AddressBar::new(cx, visible_address(&tabs)));
        let sidebar = Sidebar::new(cx);
        let browser = Self {
            home_search: cx.new(|cx| {
                AddressBar::with_placeholder(cx, "", "Search Google or enter an address")
            }),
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
            error: None,
            viewport: ViewportState::default(),
            sidebar,
            agent: None,
            full_agent: false,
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
        {
            crate::icons::sync_dock_icon(window.appearance());
            cx.observe_window_appearance(window, |_, window, _| {
                crate::icons::sync_dock_icon(window.appearance());
            })
            .detach();
        }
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
                home.on_show_browser(move |window, cx| {
                    let _ = browser.update(cx, |view, cx| view.show_browser(window, cx));
                });
            });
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

fn visible_address(tabs: &Tabs) -> String {
    tabs.active()
        .map(|tab| tab.address.as_str())
        .filter(|address| *address != NEW_TAB)
        .unwrap_or_default()
        .into()
}
