mod appearance;
#[cfg(target_os = "macos")]
mod chrome_pages;
mod containers;
mod context;
mod data;
mod discard;
mod dns;
pub use energy::EnergySaver;
mod energy;
mod extension_actions;
mod extension_install;
mod extension_panel;
mod extension_requests;
mod extension_storage;
mod extension_windows;
mod extensions;
mod identity;
mod layout;
mod network;
mod page_menu;
mod page_tools;
mod pages;
mod performance;
mod preferences;
mod pump_schedule;
mod security;
mod session;
mod shutdown;
mod split;
mod startup;
mod task_info;
mod task_notes;
mod task_watch;
mod transfer;
mod web_app;

pub use extension_requests::ExtensionRequest;
pub(crate) use extension_requests::keep as keep_extension_request;
pub use extensions::ExtensionsPage;
pub use network::ProxyRoute;
pub use page_tools::BrowserTask;
pub use security::{MixedContent, PageCertificate};
pub use startup::Startup;
pub use task_info::TaskKind;

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    rc::{Rc, Weak},
    sync::{
        Arc,
        atomic::AtomicBool,
        mpsc::{self, Receiver, Sender},
    },
    time::Instant,
};

use browser_core::{EngineEvent, NavigationCommand, SitePreferences, TabId, WebPreferences};
#[cfg(not(target_os = "macos"))]
use cef::ImplBrowserHost as _;
use cef::{ImplWindow as _, RequestContext};

use crate::{
    InternalPage, InternalRequest, client,
    page::Page,
    scheme::{InternalPages, PageProvider},
};

pub(crate) use pump_schedule::Awaited;
pub use shutdown::MessagePump;

pub struct Engine {
    pages: HashMap<TabId, Page>,
    events: Receiver<EngineEvent>,
    sender: Sender<EngineEvent>,
    active: Option<TabId>,
    secondary: Option<TabId>,
    background: HashSet<TabId>,
    group: Rc<context::ContextGroup>,
    context: Option<RequestContext>,
    extensions_window: Option<cef::Window>,
    #[cfg(target_os = "windows")]
    extensions_capture: crate::CapturePolicy,
    #[cfg(target_os = "windows")]
    extensions_excluded: bool,
    page_provider: Option<PageProvider>,
    internal_pages: Option<Arc<InternalPages>>,
    site_preferences: SitePreferences,
    web_preferences: WebPreferences,
    /// What the profile holds its pages to: a slower network and processor.
    limits: browser_core::ResourceLimits,
    /// The origin this window's pages stay on when the window is a web app's.
    app_scope: Option<String>,
    https: Arc<crate::scheme::HttpsPolicy>,
    styles: Arc<crate::page_styles::PageStyles>,
    user_agent: Arc<std::sync::RwLock<String>>,
    last_idle_check: Instant,
    permissions: client::permissions::Permissions,
    guest: bool,
    closing: bool,
    downloads: crate::downloads::Downloads,
    drops: client::drops::Drops,
    runtime: Runtime,
    /// The container each tab's page is kept in, when it is not the profile's own.
    containers: HashMap<TabId, String>,
    last_discard_check: Instant,
    /// Popups the window's pages opened, kept until their tabs take them.
    popups: crate::popups::Popups,
    /// Pages of Chrome style whose window is made and whose browser is not yet.
    #[cfg(target_os = "macos")]
    chrome_pending: HashMap<TabId, chrome_pages::PendingChrome>,
    /// The address a tab's page opens at when it is made, instead of its tab's: one of Chromium's
    /// own pages that Sid's address rules would not let through.
    start_overrides: HashMap<TabId, String>,
    /// The popup of an extension's button, while one is open.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    extension_popup: RefCell<Option<crate::extensions::ExtensionPopup>>,
    /// An extension's side panel, while one is open, and the one last closed, kept out of sight
    /// since then (`runtime/extension_panel.rs`).
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    extension_panel: RefCell<Option<crate::extensions::ExtensionPanel>>,
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    parked_panel: RefCell<Option<(crate::extensions::ExtensionPanel, Instant)>>,
}

#[derive(Clone)]
pub struct Runtime(Rc<RuntimeState>);

#[derive(Default)]
struct RuntimeState {
    ready: Arc<AtomicBool>,
    quitting: Cell<bool>,
    stopped: Cell<bool>,
    live_engines: Cell<usize>,
    retired: RefCell<Vec<shutdown::ClosingPages>>,
    retired_extensions: RefCell<Vec<(cef::Window, Rc<context::ContextGroup>)>>,
    root: std::path::PathBuf,
    contexts: RefCell<HashMap<u64, Rc<context::ContextGroup>>>,
    /// Private windows' contexts, one a profile, which its private windows share.
    incognito_contexts: RefCell<HashMap<u64, Weak<context::ContextGroup>>>,
    /// Every context kept in memory, by the profile whose network it uses.
    private: RefCell<Vec<(u64, Weak<context::ContextGroup>)>>,
    /// Each profile's route and blocking, which all of its contexts share.
    networks: RefCell<HashMap<u64, network::ProfileNetwork>>,
}

pub enum Storage {
    Default,
    Profile(u64),
    /// A private window of a profile, kept in memory and going out as that profile does.
    Incognito(u64),
    /// A private window of no profile, going out as the Default profile does.
    Guest,
    /// A private window whose pages go out through Tor and nowhere else, on a network of its own: it
    /// has no way out until Tor can carry traffic (`Runtime::set_tor_route`), and meanwhile no
    /// page of it loads.
    Tor,
}

impl Engine {
    fn with_context(runtime: Runtime, group: Rc<context::ContextGroup>, guest: bool) -> Self {
        let (sender, events) = mpsc::channel();
        runtime.0.live_engines.set(runtime.0.live_engines.get() + 1);
        group.open_windows.set(group.open_windows.get() + 1);
        let mut web_preferences = WebPreferences::default();
        if guest {
            web_preferences.block_third_party_cookies = true;
        }
        let https = Arc::new(crate::scheme::HttpsPolicy::new(
            (!guest && !group.private).then(|| group.network.web_risk.clone()),
        ));
        let styles = Arc::<crate::page_styles::PageStyles>::default();
        let user_agent = Arc::<std::sync::RwLock<String>>::default();
        let drops = client::drops::Drops::default();
        let popups = crate::popups::Popups::new(crate::popups::Shared {
            downloads: group.downloads.clone(),
            https: https.clone(),
            styles: styles.clone(),
            user_agent: user_agent.clone(),
            blocks_ads: group.network.blocks_ads.clone(),
            tally: if guest || group.private {
                Arc::default()
            } else {
                group.network.tally.clone()
            },
            drops: drops.clone(),
        });
        Self {
            pages: HashMap::new(),
            events,
            sender,
            active: None,
            secondary: None,
            background: HashSet::new(),
            context: None,
            extensions_window: None,
            #[cfg(target_os = "windows")]
            extensions_capture: Default::default(),
            #[cfg(target_os = "windows")]
            extensions_excluded: false,
            page_provider: None,
            internal_pages: None,
            site_preferences: SitePreferences::default(),
            web_preferences,
            limits: browser_core::ResourceLimits::NONE,
            app_scope: None,
            https,
            styles,
            user_agent,
            last_idle_check: Instant::now(),
            permissions: Default::default(),
            guest,
            closing: false,
            downloads: group.downloads.clone(),
            drops,
            group,
            runtime,
            containers: HashMap::new(),
            last_discard_check: Instant::now(),
            popups,
            #[cfg(target_os = "macos")]
            chrome_pending: HashMap::new(),
            start_overrides: HashMap::new(),
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            extension_popup: RefCell::new(None),
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            extension_panel: RefCell::new(None),
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            parked_panel: RefCell::new(None),
        }
    }

    pub fn set_internal_pages(
        &mut self,
        serve: impl Fn(InternalRequest) -> InternalPage + Send + Sync + 'static,
    ) {
        self.page_provider = Some(Arc::new(serve));
    }

    /// The files of the last drag over one of the settings pages, once.
    pub fn take_dropped_files(&self) -> Vec<std::path::PathBuf> {
        self.drops.take()
    }

    pub fn take_events(&mut self) -> Vec<EngineEvent> {
        crate::extensions::tick_strays();
        self.watch_extension_popup();
        self.watch_extension_panel();
        self.sample_sound();
        let mut output = Vec::new();
        for event in self.events.try_iter() {
            if let EngineEvent::Closed(id) = event {
                self.permissions.cancel(id);
                self.popups.forget(id);
                #[cfg(target_os = "macos")]
                self.chrome_pending.remove(&id);
                self.start_overrides.remove(&id);
                self.containers.remove(&id);
                if let Some(page) = self.pages.remove(&id)
                    && !page.is_closed()
                {
                    self.runtime.retire(vec![page], self.group.clone());
                }
                if self.active == Some(id) {
                    self.active = None;
                }
                if self.secondary == Some(id) {
                    self.secondary = None;
                }
                self.background.remove(&id);
            }
            if let EngineEvent::Address(id, address) = &event
                && let Some(page) = self.pages.get(id)
            {
                self.permissions.cancel(*id);
                self.apply_zoom(page, address);
            }
            output.push(event);
        }
        output
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub fn set_overlay(&mut self, overlay: Option<crate::OverlayRect>) {
        if let Some(page) = self.active.and_then(|id| self.pages.get_mut(&id)) {
            page.set_overlay(overlay);
        }
    }

    /// The page in front is cut open where a card of Sid's stays over it (the default-browser
    /// card), and no other page is. Said again as `set_overlay` is; what has not changed costs
    /// nothing.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub fn set_card(&mut self, card: Option<crate::OverlayRect>) {
        for (id, page) in &mut self.pages {
            page.set_card(card.filter(|_| self.active == Some(*id)));
        }
    }

    /// The pages of `notches` give up their bottom right corner from where each is told, and no
    /// other page gives up any: the chip of a split view's pane stands in it (a Mac cuts the
    /// page's window so). Said again each time the window is laid out; what has not changed costs
    /// nothing.
    #[cfg(target_os = "macos")]
    pub fn set_notches(&mut self, notches: &[(TabId, crate::Notch)]) {
        for (id, page) in &mut self.pages {
            page.set_notch(
                notches
                    .iter()
                    .find(|(tab, _)| tab == id)
                    .map(|(_, notch)| *notch),
            );
        }
    }

    pub fn has_active_page(&self) -> bool {
        self.active.is_some()
    }

    /// A request of an agent's run: the agent reads the Web Store as the Store wrote it
    /// (`hand_to_agent`).
    pub fn agent_request(
        &mut self,
        id: TabId,
        request: crate::PageRequest,
        reply: Sender<crate::PageReply>,
    ) {
        self.hand_to_agent(id);
        self.page_request(id, request, reply);
    }

    /// A request of Sid's own (the search a site offers, a tab's preview, a translation): the
    /// page is left as the person sees it. Such requests came on every load, and the first
    /// one gave the Store's "Add to Chrome" back (2026-12-11).
    pub fn page_request(
        &mut self,
        id: TabId,
        request: crate::PageRequest,
        reply: Sender<crate::PageReply>,
    ) {
        if let Some(page) = self.pages.get_mut(&id) {
            page.agent_request(request, reply);
        } else {
            let _ = reply.send(Err("The browser page is unavailable.".into()));
        }
    }

    /// An agent or a program works on the page from now on: the Web Store's install button
    /// says "Chrome" again, as the Store wrote it.
    pub fn hand_to_agent(&mut self, id: TabId) {
        if let Some(page) = self.pages.get(&id) {
            page.stop_store_words();
            if self.background.contains(&id) {
                page.agent_frames(true);
            }
        }
    }

    pub fn hide_active(&mut self) {
        if let Some(id) = self.active.take() {
            self.permissions.cancel(id);
            if let Some(page) = self.pages.get(&id) {
                page.set_foreground(false);
            }
        }
    }

    pub fn command(&self, id: TabId, command: NavigationCommand) -> bool {
        self.pages
            .get(&id)
            .is_some_and(|page| page.command(command))
    }

    pub fn focus(&self, active: bool) {
        self.name_stray_target();
        if let Some(page) = self.active.and_then(|id| self.pages.get(&id)) {
            page.focus(active);
        }
    }

    /// Names this window as where a page that a window of Chromium's own shows is opened as a tab
    /// (`extensions/strays.rs`), when it is a window of the regular profile.
    pub(crate) fn name_stray_target(&self) {
        if !self.guest
            && !self.group.private
            && let Some(id) = self.active
        {
            crate::extensions::set_stray_target(&self.sender, id);
        }
    }

    /// Where the keyboard is, for the diagnostics log (`diagnostic`): the key window and what is
    /// first to take a key in it, when the active page is of this system's kind.
    pub fn keyboard_state(&self) -> String {
        self.active
            .and_then(|id| self.pages.get(&id))
            .map_or_else(|| "no page".to_owned(), Page::keyboard_state)
    }

    /// Whether the active page's own window has the keyboard. On the Mac a page of Chrome style is
    /// a window over Sid's, so the person who clicks in the page, a site's own button for the
    /// camera for one, has made Sid's window lose the key.
    pub fn page_has_keyboard(&self) -> bool {
        self.active
            .and_then(|id| self.pages.get(&id))
            .is_some_and(Page::has_keyboard)
    }

    /// Has the page of `tab` give the screen back, as its own way out would.
    #[cfg(not(target_os = "macos"))]
    pub fn exit_full_screen(&self, tab: TabId) {
        if let Some(host) = self.pages.get(&tab).and_then(Page::host) {
            host.exit_fullscreen(1);
        }
    }

    pub fn answer_permission(&self, tab: TabId, id: u64, allow: bool) {
        self.permissions
            .answer(id, allow && self.active == Some(tab));
    }

    pub fn close(&mut self, id: TabId) {
        self.background.remove(&id);
        self.permissions.cancel(id);
        self.popups.refuse(id);
        #[cfg(target_os = "macos")]
        self.chrome_pending.remove(&id);
        if let Some(page) = self.pages.get_mut(&id) {
            page.close();
        }
    }

    pub fn close_all(&mut self) {
        self.close_extension_popup();
        self.end_extension_panels();
        self.release_window();
        self.retire_extensions();
        self.popups.close_all();
        for page in self.pages.values_mut() {
            page.close();
        }
    }

    /// Whether the engine would take another tab id for a popup its pages may open.
    pub fn wants_popup_id(&self) -> bool {
        self.popups.wants_id()
    }

    /// An id from `Tabs::reserve_id` for a popup a page opens later.
    pub fn give_popup_id(&self, id: TabId) {
        self.popups.give_id(id);
    }

    /// The window will not take in a popup it was told about: its page goes.
    pub fn refuse_popup(&mut self, id: TabId) {
        self.popups.refuse(id);
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn active_page(&self) -> Option<&Page> {
        self.active.and_then(|id| self.pages.get(&id))
    }
}

impl Engine {
    fn release_window(&mut self) {
        if !std::mem::replace(&mut self.closing, true) {
            let windows = &self.group.open_windows;
            windows.set(windows.get() - 1);
        }
    }

    fn retire_extensions(&mut self) {
        if let Some(window) = self.extensions_window.take()
            && window.is_closed() == 0
        {
            self.runtime
                .0
                .retired_extensions
                .borrow_mut()
                .push((window, self.group.clone()));
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.release_window();
        self.retire_extensions();
        self.popups.close_all();
        self.runtime.retire(
            self.pages.drain().map(|(_, page)| page).collect(),
            self.group.clone(),
        );
        let count = &self.runtime.0.live_engines;
        count.set(count.get() - 1);
    }
}
