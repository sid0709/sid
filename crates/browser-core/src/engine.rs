use crate::{SitePermission, TabId};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Navigation {
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

#[derive(Clone, Debug)]
pub enum NavigationCommand {
    Load(String),
    Back,
    Forward,
    Reload,
    /// Loads the page again without the cache, as ⇧⌘R does.
    ReloadIgnoringCache,
    Stop,
    Edit(EditCommand),
    Print,
    Find {
        text: String,
        forward: bool,
        next: bool,
    },
    StopFinding,
}

#[derive(Clone, Copy, Debug)]
pub enum EditCommand {
    Cut,
    Copy,
    Paste,
    SelectAll,
}

#[derive(Debug, Default)]
pub struct PageMenu {
    pub x: i32,
    pub y: i32,
    pub link: Option<String>,
    pub has_selection: bool,
    pub editable: bool,
    pub frame: String,
    pub selection: String,
    pub image: Option<String>,
    pub can_cut: bool,
    pub can_copy: bool,
    pub can_paste: bool,
    pub can_select_all: bool,
    /// The misspelled word under the pointer in a field, if any, and the spell checker's
    /// suggestions for it.
    pub misspelled: String,
    pub suggestions: Vec<String>,
    /// The video or audio under the pointer, if any.
    pub media: Option<PageMedia>,
    /// The entries extensions added to this menu (`chrome.contextMenus`), which Chromium made and
    /// which only Chromium can run: the engine keeps the menu's callback until one is chosen
    /// (`Engine::run_page_menu_command`) or the menu is let go (`Engine::cancel_page_menu`).
    pub extensions: Vec<PageMenuItem>,
}

/// An entry of a page menu that Chromium made for an extension.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageMenuItem {
    /// An entry that runs: `command` is Chromium's number for it, which the engine hands back.
    Command {
        command: i32,
        label: String,
        enabled: bool,
        /// A check box or radio button that is on.
        checked: bool,
    },
    Separator,
    /// Entries under a title (an extension that adds several is shown under its name).
    Submenu {
        label: String,
        items: Vec<PageMenuItem>,
    },
}

/// A video or audio element the page menu was opened on, and its state.
#[derive(Clone, Debug, Default)]
pub struct PageMedia {
    pub video: bool,
    /// Its address, when it is a web address.
    pub source: Option<String>,
    pub paused: bool,
    pub muted: bool,
    pub looping: bool,
    pub controls: bool,
    pub can_loop: bool,
    pub can_toggle_controls: bool,
    pub has_audio: bool,
    pub can_picture_in_picture: bool,
    pub in_picture_in_picture: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum BrowserShortcut {
    Address,
    NewTab,
    NewWindow,
    Incognito,
    Find,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    CloseTab,
    CloseWindow,
    ReopenTab,
    SearchTabs,
    NextTab,
    PreviousTab,
    Back,
    Forward,
    Reload,
    Bookmark,
    CopyAddress,
    History,
    Settings,
    AgentPanel,
    Autofill,
    Lasso,
    SelectText,
    CaretBrowsing,
    TabSidebar,
    Stop,
    HardReload,
    Print,
    ViewSource,
    BookmarkAllTabs,
    BookmarksBar,
    TaskManager,
    /// Developer Tools beside the page: open them, or close them.
    DevTools,
    /// Developer Tools on their console.
    DevToolsConsole,
    /// Developer Tools' switch for picking an element out of the page.
    InspectElements,
    /// F11: the window over the whole screen, and back.
    #[cfg(not(target_os = "macos"))]
    FullScreen,
    /// Every tab at once (Ctrl+Shift+\ on Windows and Linux).
    #[cfg(not(target_os = "macos"))]
    TabOverview,
    /// ⌘1 to ⌘8 select the tab at that place in the strip; ⌘9 the last one (`9`).
    SelectTab(u8),
}

/// Where a link the page asked to open should go: ⌘ or middle click opens it in the
/// background, ⇧⌘ in the foreground, and ⇧ in a new window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkTarget {
    Background,
    Foreground,
    Window,
}

#[derive(Debug)]
pub enum EngineEvent {
    Address(TabId, String),
    Title(TabId, String),
    Favicon {
        tab: TabId,
        address: String,
        png: Vec<u8>,
    },
    Navigation(TabId, Navigation),
    Inactive(TabId, bool),
    LoadFailed(TabId, String),
    /// The administrator's policy blocks the site a tab was about to open.
    Blocked {
        tab: TabId,
        address: String,
    },
    /// A page the dangerous-site lists name was about to open in a tab, and was stopped;
    /// `address` is where the tab was headed. The shell shows the warning page instead.
    Dangerous {
        tab: TabId,
        address: String,
        threat: crate::Threat,
        source: crate::ThreatSource,
    },
    /// HTTPS-first asked for a page over HTTPS and that failed; `address` is its HTTP address.
    HttpsUnavailable {
        tab: TabId,
        address: String,
    },
    OpenTab(TabId, String),
    Closed(TabId),
    Shortcut(TabId, BrowserShortcut),
    PageMenu(TabId, PageMenu),
    FindResult {
        tab: TabId,
        count: i32,
        active: i32,
    },
    Focused(TabId),
    /// A page asked for the whole screen (a video's button), or gave it back.
    #[cfg(not(target_os = "macos"))]
    FullScreen(TabId, bool),
    Permission(TabId, PermissionPrompt),
    /// A link the page opened with a modifier key, or a middle click.
    OpenLink(TabId, String, LinkTarget),
    /// Whether the page is playing sound from an audio or video output stream.
    Audible(TabId, bool),
    /// The page needs a new renderer before it can be shown again.
    RendererTerminated(TabId, RendererExit),
    /// A page opened a popup (`window.open`, a link with a target) that the engine keeps as a
    /// page of its own, so that it can still talk to its opener. `tab` is an id the window
    /// reserved ahead with `Tabs::reserve_id`; the page is taken in when that tab is shown.
    PopupOpened {
        opener: TabId,
        tab: TabId,
        address: String,
        background: bool,
        /// The page asked for a window of its own beside it, as for a sign-in or a payment, and not for a tab.
        is_window: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RendererExit {
    Crash,
    MemoryEviction,
}

#[derive(Debug)]
pub struct PermissionPrompt {
    pub id: u64,
    pub origin: String,
    pub descriptions: Vec<&'static str>,
    /// The permissions of a site that an answer is kept as, for the kinds of the request that have
    /// one. A site's list of permissions shows them from then on.
    pub permissions: Vec<SitePermission>,
}
