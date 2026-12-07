mod address_actions;
mod agent;
mod ai_groups;
mod ai_switch;
mod annotations;
mod app_list;
mod appearance;
mod bookmark_editor;
mod bookmark_folders;
mod bookmarks;
mod collections;
mod context_page;
pub(crate) mod context_tabs;
mod crash_restore;
mod default_browser;
mod devtools;
mod diary;
pub(crate) mod downloads;
mod engine;
pub(crate) mod extensions;
mod favicons;
mod find;
mod history_text;
mod lasso;
mod menu;
mod tab_actions;
pub(crate) mod tab_drag;
mod tab_preview_card;
mod tab_previews;
mod tab_transfer;
mod tasks;
mod web_app;

pub(crate) mod drag;
mod navigation;
pub(crate) mod navigation_lists;
mod page_capture;
mod page_popups;
mod popup;
mod rail_peek;
mod save_page;

#[cfg(unix)]
mod control;
#[cfg(unix)]
mod control_bar;
mod describe_image;
mod gestures;
mod hide_elements;
mod https_fallback;
mod link_preview;
mod page_interaction;
mod page_media;
mod private_lock;
mod profile;
mod profile_state;
mod recently_closed;
mod routines;
pub(crate) mod runs;
mod scheduled;
mod screen;
mod settings;
mod shortcuts;
mod sign_in_bar;
mod site_search;
pub(crate) mod suggestions;
mod tab_context;
mod tor;
mod translation;
mod view;

pub(crate) use annotations::AnnotationEdit;
pub(crate) use app_list::WebAppEdit;
pub(crate) use bookmark_folders::BookmarkEdit;
pub(crate) use collections::{Clipping, CollectionEdit};
pub(crate) use profile::ProfileWriter;
pub(crate) use profile::{DIALS, demo_data, initial_profile, initial_tabs};
pub(crate) use scheduled::StartError;
pub(crate) use settings::AliasView;
pub(crate) use settings::PasswordAction;

use std::{path::PathBuf, time::Duration};

use browser_core::{NEW_TAB, PageMenu, Profile, TabId, Tabs};
use engine_cef::Engine;
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, SharedString, Timer, Window,
};

use agent_home::{AgentHome, LiveRequest};

use crate::{
    address_bar::AddressBar,
    agent_settings::AgentHub,
    app,
    chrome::{
        RailMode, RailMotion, WORKSPACES,
        popup::{Popup, SitePage},
        tabs::{HorizontalTabScroll, TabTransitions},
    },
    sidebar::{Sidebar, agent::Run},
    viewport::ViewportState,
};

pub(crate) struct BrowserWindow {
    pub(crate) address: Entity<AddressBar>,
    pub(crate) home_search: Entity<AddressBar>,
    pub(crate) popup_input: Entity<AddressBar>,
    pub(crate) bookmark_url: Entity<AddressBar>,
    find_input: Entity<AddressBar>,
    find: find::FindState,
    translation: translation::Translations,
    suggestions: suggestions::Suggestions,
    favicons: favicons::Favicons,
    recent_downloads: bool,
    tab_previews: tab_previews::TabPreviews,
    history_text_tasks: std::collections::HashMap<TabId, gpui::Task<()>>,
    address_new_tab: bool,
    default_browser_status: Option<bool>,
    default_browser_check: bool,
    pub(crate) tabs: Tabs,
    pub(crate) profile: Profile,
    pub(crate) popup: Option<Popup>,
    /// The page of the site's panel that is shown, while that popup is open.
    pub(crate) site_page: SitePage,
    pub(crate) context_submenu: Option<&'static str>,
    pub(crate) popup_anchor: Option<gpui::Point<gpui::Pixels>>,
    /// The panel the toolbar menus are drawn in, over the window and past its edges.
    #[cfg(target_os = "macos")]
    pub(crate) menu_panel: crate::chrome::popup::toolbar::MenuPanels,
    /// Where the proxy's chip was last drawn: its card opens under it.
    pub(crate) proxy_chip: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    /// The counts the open shield card shows, and when it was drawn with them.
    shield_counts: Option<((u32, u32), std::time::Instant)>,
    pub(crate) page_menu: PageMenu,
    /// The back or forward list a long press or right click on Back or Forward shows.
    pub(crate) navigation_lists: navigation_lists::NavigationLists,
    /// The sign-in bar's offer: save a sign-in a page sent, or use a strong password.
    sign_in_offer: Option<sign_in_bar::SignInOffer>,
    https_fallback: Option<https_fallback::HttpsFallback>,
    private_lock: private_lock::PrivateLock,
    pub(crate) fill_offer: Option<settings::FillOffer>,
    /// Tabs and sites whose suggestion the person turned down, until the tab leaves the site.
    pub(crate) fill_declined: Vec<(TabId, String)>,
    /// Tabs whose page has media, whether it plays, and its title.
    pub(crate) media_tabs: std::collections::HashMap<TabId, (bool, String)>,
    /// The profile's extensions as the toolbar shows them.
    pub(crate) extension_bar: extensions::ExtensionBar,
    /// The extension whose popup is open under its button.
    pub(crate) extension_popup: Option<String>,
    /// The tab that shows a link's preview beside the page.
    link_preview: Option<TabId>,
    pub(crate) rail: RailMotion,
    /// Whether the collapsed sidebar is opened over the page, and where the pointer is.
    pub(crate) peek: rail_peek::RailPeek,
    /// The window moves by its handles only, for as long as it lives.
    _drag: drag::Adopted,
    pub(crate) horizontal_tab_scroll: HorizontalTabScroll,
    pub(crate) tab_transitions: TabTransitions,
    /// Where the strips drew the tabs, and the drag of tabs that is going on.
    pub(crate) tab_drag: tab_drag::TabDrag,
    pub(crate) start_spin: usize,
    pub(crate) start_customize: bool,
    pub(crate) clock: time::OffsetDateTime,
    pub(crate) profile_id: Option<u64>,
    pub(crate) kind: app::WindowProfile,
    disk: Option<app::ProfileWindow>,
    account: Option<app::account::AccountService>,
    account_revision: u64,
    account_toast: Option<settings::account_tabs::TabNotice>,
    aliases: Option<settings::AliasSession>,
    profile_baseline: Option<(u64, Profile)>,
    pub(crate) engine: Engine,
    pub(crate) viewport: ViewportState,
    pub(crate) sidebar: Sidebar,
    pub(crate) agent: Option<Entity<AgentHome>>,
    pub(crate) full_agent: bool,
    /// Highlights on the page that is open: what was painted, and where to scroll to.
    pub(crate) annotations: annotations::AnnotationState,
    /// Set when this window is a web app's: a site in a window of its own, with no tabs or toolbar.
    pub(crate) web_app: Option<web_app::WebAppMode>,
    pub(crate) full_run: Option<Run>,
    /// What the Full Agent's missions keep of each other, for the next one.
    full_chat: crate::sidebar::agent::Chat,
    pub(crate) page_focus: FocusHandle,
    pub(crate) error: Option<SharedString>,
    session_file: Option<PathBuf>,
    closing: bool,
    google_sign_in: Option<settings::GoogleSignIn>,
    system_light: bool,
    lasso_watch: lasso::LiveWatch,
    lasso_selection: Option<(TabId, String, lasso::Selection)>,
    lasso_selecting: Option<(TabId, String)>,
    internal_pages: crate::pages::Pages,
    /// What this window last told its settings pages of the agent's settings: their revision,
    /// whether a run is on and whether the panel is shown.
    agent_seen: Option<(u64, bool, bool)>,
    vault: Option<settings::VaultWatch>,
    /// When the inactive tabs were last checked for closing.
    last_archive_check: Option<std::time::Instant>,
    /// When the session was last checkpointed, and what it was then.
    last_checkpoint: Option<(std::time::Instant, String)>,
    /// The scheduled task this window runs, in a tab of its own.
    runs: runs::RunManager,
    /// The steps being recorded on a page of this window, and the routine being replayed.
    recording: Option<routines::Recording>,
    replaying: Option<routines::Replaying>,
    /// A page menu held while the right button may be a gesture, and the pages told gestures are on.
    gestures: gestures::Gestures,
}

impl BrowserWindow {
    pub(crate) fn new(
        mut engine: Engine,
        tabs: Tabs,
        kind: app::WindowProfile,
        disk: Option<app::ProfileWindow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let profile_id = kind.id();
        let session_file = disk
            .as_ref()
            .and_then(|disk| disk.path())
            .map(PathBuf::from);
        let account = session_file
            .as_deref()
            .and_then(std::path::Path::parent)
            .and_then(|folder| {
                let device_name = format!("Sid ({})", std::env::consts::OS);
                app::account::for_profile(folder, &device_name)
            });
        let profile_baseline = disk.as_ref().map(app::ProfileWindow::snapshot);
        let mut profile = profile_baseline
            .as_ref()
            .map(|(_, profile)| profile.clone())
            .unwrap_or_default();
        if kind.is_private() {
            profile.use_private_defaults();
        }
        let address = cx.new(|cx| AddressBar::new(cx, visible_address(&tabs)));
        let mut sidebar = Sidebar::new(cx);
        // The agent's chats are kept with the profile, and not at all in a private window.
        sidebar.keep_in(
            session_file
                .as_deref()
                .and_then(std::path::Path::parent)
                .filter(|_| !kind.is_private())
                .map(|folder| folder.join("agent-chats")),
        );
        // The window moves by its handles, which Sid follows itself; nothing pressed in it is to
        // take it along, a tab being dragged least of all.
        drag::pin(window);
        let system_light = crate::appearance::system_is_light(window);
        let internal_pages = crate::pages::Pages::new(
            &mut engine,
            cx.global::<AgentHub>().clone(),
            &profile,
            kind.is_private(),
            kind.is_private(),
            system_light,
        );
        Self::load_web_risk(
            &engine,
            session_file.as_deref().and_then(std::path::Path::parent),
            cx,
        );
        engine.set_site_preferences(&profile.site_preferences);
        engine.set_web_preferences(&profile.preferences.web);
        engine.set_limits(&profile.preferences.performance.limits());
        engine.set_download_preferences(&profile.preferences.downloads);
        let mut browser = Self {
            home_search: cx.new(|cx| {
                AddressBar::with_placeholder(cx, "", crate::locale::t("Search or enter an address"))
            }),
            popup_input: cx.new(|cx| AddressBar::with_placeholder(cx, "", "")),
            bookmark_url: cx.new(|cx| AddressBar::with_placeholder(cx, "", "Address")),
            find_input: cx.new(|cx| AddressBar::with_placeholder(cx, "", "Find in page")),
            find: Default::default(),
            translation: Default::default(),
            suggestions: Default::default(),
            favicons: Default::default(),
            recent_downloads: false,
            tab_previews: Default::default(),
            history_text_tasks: Default::default(),
            address_new_tab: false,
            default_browser_status: None,
            default_browser_check: false,
            profile_baseline,
            disk,
            account,
            account_revision: u64::MAX,
            account_toast: None,
            aliases: None,
            kind,
            profile,
            popup: None,
            site_page: SitePage::default(),
            context_submenu: None,
            popup_anchor: None,
            #[cfg(target_os = "macos")]
            menu_panel: Default::default(),
            proxy_chip: Default::default(),
            shield_counts: None,
            page_menu: PageMenu::default(),
            navigation_lists: Default::default(),
            sign_in_offer: None,
            https_fallback: None,
            private_lock: Default::default(),
            fill_offer: None,
            fill_declined: Vec::new(),
            media_tabs: Default::default(),
            extension_bar: Default::default(),
            extension_popup: None,
            link_preview: None,
            rail: RailMotion::default(),
            peek: Default::default(),
            _drag: drag::adopt(window),
            horizontal_tab_scroll: HorizontalTabScroll::default(),
            tab_transitions: TabTransitions::default(),
            tab_drag: Default::default(),
            start_spin: 0,
            start_customize: false,
            clock: local_now(),
            profile_id,
            address,
            tabs,
            engine,
            session_file,
            closing: false,
            google_sign_in: None,
            system_light,
            lasso_watch: Default::default(),
            lasso_selection: None,
            lasso_selecting: None,
            internal_pages,
            agent_seen: None,
            vault: None,
            last_archive_check: None,
            last_checkpoint: None,
            runs: runs::RunManager::new(cx),
            recording: None,
            replaying: None,
            gestures: Default::default(),
            error: None,
            viewport: ViewportState::default(),
            sidebar,
            agent: None,
            full_agent: false,
            annotations: Default::default(),
            web_app: None,
            full_run: None,
            full_chat: Default::default(),
            page_focus: cx.focus_handle(),
        };
        // A restored tab keeps its container, which the engine must know before it loads the page.
        let containers: Vec<_> = browser
            .tabs
            .iter()
            .filter_map(|tab| Some((tab.id, tab.container.clone()?)))
            .collect();
        for (id, name) in containers {
            browser.engine.set_container(id, Some(&name));
        }
        app::install_window_lifecycle(window, cx);
        browser.refresh_default_browser(window, cx);
        cx.observe_window_activation(window, |browser, window, cx| {
            if window.is_window_active() {
                // The system's Reduce motion may have changed while Sid was away.
                let reduce = cx
                    .global::<app::RuntimeSettings>()
                    .preferences()
                    .reduce_motion;
                crate::chrome::motion::refresh(reduce);
                browser.refresh_default_browser(window, cx);
                if let Some(account) = &browser.account {
                    account.nudge_sync();
                    browser.sync_profile(false, window, cx);
                }
                // The key file can be changed outside Sid: look again when the person comes back.
                if !browser.kind.is_private() {
                    cx.global::<AgentHub>().touch();
                }
            } else if cfg!(target_os = "macos")
                && browser.popup.is_some_and(|popup| popup.toolbar_menu())
            {
                // A toolbar menu is a panel of its own, over every window
                // (`chrome/popup/toolbar/panel.rs`): it goes when the window is left, for the page
                // or another app, as a menu of the system does. At once, as the window may not draw
                // again soon: it may be going into the Dock.
                browser.dismiss_popup();
                #[cfg(target_os = "macos")]
                browser.menu_panel.sync(None, window, cx);
                cx.notify();
            }
        })
        .detach();
        cx.observe(&browser.find_input, |view, _, cx| view.query_find(cx))
            .detach();
        cx.observe_in(&browser.address, window, |view, _, window, cx| {
            view.request_suggestions(window, cx);
        })
        .detach();
        cx.on_blur(
            &browser.address.read(cx).focus_handle(cx),
            window,
            |view, _, cx| {
                view.address_new_tab = false;
                view.clear_suggestions(cx);
            },
        )
        .detach();
        cx.observe(&browser.popup_input, |view, _, cx| {
            if view.popup == Some(Popup::TabSearch) {
                cx.notify();
            }
        })
        .detach();
        #[cfg(target_os = "macos")]
        crate::icons::sync_dock_icon(window.appearance());
        cx.observe_window_appearance(window, Self::system_appearance_changed)
            .detach();
        for input in [
            &browser.address,
            &browser.home_search,
            &browser.popup_input,
            &browser.bookmark_url,
            &browser.find_input,
            &browser.sidebar.input,
            browser.sidebar.model_search(),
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
        cx.observe(browser.sidebar.model_search(), |view, _, cx| {
            view.sidebar.model_searched(cx);
            cx.notify();
        })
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
        if browser.account.is_some() {
            cx.spawn_in(window, async move |view, cx| {
                loop {
                    Timer::after(Duration::from_secs(2)).await;
                    if view
                        .update_in(cx, |browser, window, cx| {
                            if window.is_window_active() {
                                browser.sync_profile(false, window, cx);
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
        }
        browser.publish_internal_pages(cx);
        if browser.profile_vault(cx).is_some() {
            browser.show_vault(cx);
        }
        if kind.is_private() || !browser.tabs.window_name().is_empty() {
            browser.refresh_selected(window, cx);
        }
        window.focus(&browser.page_focus);
        browser
    }

    pub(crate) fn workspace_names(&self) -> impl Iterator<Item = &str> {
        WORKSPACES
            .iter()
            .take(if self.kind.is_private() {
                1
            } else {
                WORKSPACES.len()
            })
            .map(|&(name, _, _)| name)
            .chain(self.profile.workspaces.iter().map(String::as_str))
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
                .stop(&mut self.engine, &mut self.tabs, "Browser window closed.");
            self.runs.stop(&mut self.engine, &mut self.tabs);
            self.stop_scheduled_on_close(cx);
            if let Some(run) = self.full_run.take() {
                run.cleanup(&mut self.engine, &mut self.tabs);
            }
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

    fn refresh_selected(&self, window: &mut Window, cx: &mut Context<Self>) {
        // A web app's window is named for the app.
        if let Some(app) = &self.web_app {
            window.set_window_title(&app.name);
            cx.notify();
            return;
        }
        if !self.address.read(cx).focus_handle(cx).is_focused(window) {
            self.sync_address(cx);
        }
        let title = if self.shows_start_page() && self.kind.is_private() {
            "Start Page"
        } else {
            self.tabs.active().map_or("Sid", |tab| tab.label())
        };
        let name = self.tabs.window_name();
        if name.is_empty() || self.kind.is_private() {
            let title = if name.is_empty() { title } else { name };
            let app = match self.kind {
                app::WindowProfile::Regular(_) => "Sid",
                app::WindowProfile::Guest => "Sid Guest",
                app::WindowProfile::Incognito(_) => "Sid Incognito",
                app::WindowProfile::Tor => "Sid Tor",
            };
            window.set_window_title(&format!("{title} — {app}"));
        } else {
            window.set_window_title(&format!("{name} — Sid"));
        }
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

    pub(crate) fn show_full_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.uses_ai() {
            return;
        }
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
        self.refresh_agent_resources(cx);
        self.engine.focus(false);
        if let Some(agent) = &self.agent {
            agent.update(cx, |home, cx| home.focus_live_prompt(window, cx));
        }
        window.refresh();
        cx.notify();
    }

    pub(crate) fn show_browser(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.full_agent = false;
        window.focus(&self.page_focus);
        window.refresh();
        cx.notify();
    }

    /// Takes the sidebar away, or brings it back as it was (wide or collapsed). From tabs across
    /// the top it brings the sidebar in.
    pub(crate) fn toggle_rail(&mut self, cx: &mut Context<Self>) {
        // From tabs across the top there is no sidebar to slide in from: it is simply there.
        let from = (!self.profile.horizontal_tabs).then(|| RailMode::of(&self.profile, false));
        if self.profile.horizontal_tabs {
            self.profile.horizontal_tabs = false;
            self.profile.hide_tabs = false;
        } else {
            self.profile.hide_tabs = !self.profile.hide_tabs;
        }
        self.after_rail_change(from, cx);
    }

    /// Narrows the sidebar to its icons, or widens it again: the button at the top of the
    /// sidebar. With the sidebar hidden or the tabs across the top it has nothing to narrow.
    pub(crate) fn toggle_rail_collapsed(&mut self, cx: &mut Context<Self>) {
        if self.profile.horizontal_tabs || self.profile.hide_tabs {
            return;
        }
        let from = RailMode::of(&self.profile, false);
        self.profile.collapse_tabs = !self.profile.collapse_tabs;
        self.after_rail_change(Some(from), cx);
    }

    fn after_rail_change(&mut self, from: Option<RailMode>, cx: &mut Context<Self>) {
        let to = RailMode::of(&self.profile, false);
        match from {
            Some(from) => self.rail.change(from, to),
            None => self.rail.settle(),
        }
        // The flyout was the old sidebar's: it does not carry over to the new one.
        self.peek = Default::default();
        self.dismiss_popup();
        self.save_profile();
        cx.notify();
    }
}

/// The offset of local time, read at startup before any thread starts: later it cannot be
/// read soundly, and `now_local` gives up.
static LOCAL_OFFSET: std::sync::OnceLock<time::UtcOffset> = std::sync::OnceLock::new();

pub(crate) fn set_local_offset(offset: time::UtcOffset) {
    let _ = LOCAL_OFFSET.set(offset);
}

pub(crate) fn local_now() -> time::OffsetDateTime {
    match LOCAL_OFFSET.get() {
        Some(offset) => time::OffsetDateTime::now_utc().to_offset(*offset),
        None => {
            time::OffsetDateTime::now_local().unwrap_or_else(|_| time::OffsetDateTime::now_utc())
        }
    }
}

fn visible_address(tabs: &Tabs) -> String {
    tabs.active()
        .map(|tab| tab.address.as_str())
        .filter(|address| *address != NEW_TAB)
        .unwrap_or_default()
        .into()
}

impl BrowserWindow {
    /// The bar that says another program is using Sid, where it can be.
    fn control_bar_shown(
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
