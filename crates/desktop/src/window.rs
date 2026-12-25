mod account_picture;
mod address_actions;
mod agent;
mod agent_pages;
mod ai_groups;
mod ai_switch;
mod annotations;
mod app_list;
mod appearance;
pub(crate) mod bell;
mod bookmark_editor;
mod bookmark_folders;
mod bookmarks;
#[cfg(target_os = "windows")]
mod caption;
mod collections;
mod context_page;
pub(crate) mod context_tabs;
mod crash_restore;
mod default_browser;
mod devtools;
pub(crate) mod downloads;
mod engine;
mod extension_settings;
mod extension_windows;
pub(crate) mod extensions;
mod favicons;
mod keeper;
mod poll_pace;
mod find;
#[cfg(not(target_os = "macos"))]
mod full_screen;
mod history_text;
mod lasso;
mod menu;
mod native_settings;
mod settings_fields;
mod shortcut_recorder;
mod tab_actions;
pub(crate) mod tab_drag;
mod tab_overview;
mod tab_preview_card;
mod tab_previews;
mod tab_transfer;
mod task_manager;
mod tasks;
mod web_app;

pub(crate) mod drag;
mod navigation;
pub(crate) mod navigation_lists;
mod page_capture;
mod page_icons;
mod page_popups;
mod popup;
mod rail_peek;
mod save_page;

#[cfg(unix)]
mod control;
#[cfg(unix)]
mod control_bar;
mod describe_image;
mod file_drop;
mod follow_layout;
mod gestures;
mod hide_elements;
mod https_fallback;
mod init;
mod link_preview;
mod picture;
mod place_pages;
mod outside_press;
mod page_interaction;
mod page_media;
mod panes;
mod private_lock;
mod profile;
mod profile_state;
mod recently_closed;
mod routines;
pub(crate) mod run_history;
pub(crate) mod runs;
mod scheduled;
mod screen;
mod settings;
#[cfg(target_os = "windows")]
mod shade;
mod shortcuts;
mod sign_in_bar;
mod site_search;
mod state;
pub(crate) mod suggestions;
mod tab_context;
pub(crate) mod tor;
mod translation;
mod view;
pub(crate) mod workspace_name;
pub(crate) mod workspace_swipe;
mod workspaces;

pub(crate) use annotations::AnnotationEdit;
pub(crate) use app_list::WebAppEdit;
pub(crate) use bookmark_folders::BookmarkEdit;
pub(crate) use collections::{Clipping, CollectionEdit};
pub(crate) use profile::ProfileWriter;
pub(crate) use profile::{DIALS, demo_data, initial_profile, initial_tabs};
pub(crate) use scheduled::StartError;
pub(crate) use settings::AliasView;
pub(crate) use settings::PasswordAction;
pub(crate) use settings_fields::SettingsForm;
pub(crate) use shortcut_recorder::{Heard, ShortcutRecorder};
use state::visible_address;
pub(crate) use state::{local_now, set_local_offset};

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
        MAIN_WORKSPACE, RailMode, RailMotion,
        popup::{Popup, SitePage},
        tabs::{HorizontalTabScroll, TabTransitions},
    },
    sidebar::Sidebar,
    viewport::ViewportState,
};

pub(crate) struct BrowserWindow {
    /// The browser view, kept between frames while only its rings turn (docs/ui-cpu.md, step 4).
    browser_part: Entity<agent_home::part::Part<BrowserWindow>>,
    /// The places of the rings that turn in the browser view, and the layer over it that draws them.
    rings: crate::chrome::rings::Rings,
    motion: Entity<crate::chrome::rings::Motion>,
    pub(crate) address: Entity<AddressBar>,
    pub(crate) home_search: Entity<AddressBar>,
    pub(crate) popup_input: Entity<AddressBar>,
    pub(crate) bookmark_url: Entity<AddressBar>,
    /// The search over the list of sections of Settings drawn in GPUI.
    pub(crate) settings_search: Entity<AddressBar>,
    /// Where the section of Settings drawn in GPUI is scrolled to, and the search it was last
    /// scrolled back to the top for.
    pub(crate) settings_scroll: gpui::ScrollHandle,
    pub(crate) settings_searched: String,
    /// What the page of the agent's runs read from the runs folder (`run_history.rs`).
    run_history: Option<run_history::History>,
    /// The address each tab showed when its section of Settings was last opened, which is when
    /// that section does what its page did when it was asked for (`window/native_settings.rs`).
    settings_opened: Vec<(TabId, String)>,
    /// Whether something the sections of Settings draw changed, so that they are drawn again.
    settings_dirty: std::cell::Cell<bool>,
    /// Whether a download was under way when the page of downloads was last drawn, and when.
    downloads_page_active: bool,
    downloads_page_drawn: Option<std::time::Instant>,
    /// The menu of choices open in Settings drawn in GPUI, by its id.
    pub(crate) settings_menu: Option<SharedString>,
    /// The fields typed in, and the sheet open, in Settings drawn in GPUI.
    pub(crate) settings_fields: settings_fields::SettingsFields,
    pub(crate) settings_sheet: Option<SharedString>,
    /// The keyboard shortcut being recorded in Settings drawn in GPUI.
    pub(crate) settings_recorder: Option<ShortcutRecorder>,
    find_input: Entity<AddressBar>,
    find: find::FindState,
    translation: translation::Translations,
    suggestions: suggestions::Suggestions,
    favicons: favicons::Favicons,
    recent_downloads: bool,
    /// The downloads under way when the window was last drawn, and when (`window/engine.rs`).
    downloads_drawn: (engine_cef::DownloadProgress, std::time::Instant),
    tab_previews: tab_previews::TabPreviews,
    pub(crate) tab_overview: tab_overview::TabOverview,
    history_text_tasks: std::collections::HashMap<TabId, gpui::Task<()>>,
    address_new_tab: bool,
    default_browser_status: Option<bool>,
    default_browser_check: bool,
    pub(crate) tabs: Tabs,
    pub(crate) profile: Profile,
    pub(crate) popup: Option<Popup>,
    /// The name of a workspace that is being typed over where it is drawn, and where.
    pub(crate) workspace_edit: Option<workspace_name::NameEdit>,
    /// The page of the site's panel that is shown, while that popup is open.
    pub(crate) site_page: SitePage,
    pub(crate) context_submenu: Option<&'static str>,
    pub(crate) popup_anchor: Option<gpui::Point<gpui::Pixels>>,
    /// The panel the menus are drawn in, over the window and past its edges.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(crate) menu_panel: crate::chrome::popup::toolbar::MenuPanels,
    /// Where the proxy's chip was last drawn: its card opens under it.
    pub(crate) proxy_chip: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    /// How much of the window's top lies above the screen, which the chrome keeps clear: the frame
    /// of a maximized window (`caption.rs`).
    #[cfg(target_os = "windows")]
    pub(crate) top_edge: f32,
    /// What the window's top row keeps clear of the system's buttons at its right end.
    #[cfg(target_os = "windows")]
    pub(crate) caption_clear: f32,
    /// The shadows that fall on the page (`shade.rs`).
    #[cfg(target_os = "windows")]
    shade: platform_windows::shade::Shade,
    /// Where the buttons that open the panels that close on a press outside them were drawn.
    pub(crate) popup_openers: crate::chrome::popup::Openers,
    /// Which parts of the search of tabs are folded away: the open tabs (bit 0), the closed ones
    /// (bit 1).
    pub(crate) tab_search_folded: std::cell::Cell<u8>,
    /// The scroll of the command bar's list, which the highlight keeps in view.
    pub(crate) command_scroll: gpui::ScrollHandle,
    /// Whether the page's own window had the keyboard at the last poll, to tell a press on it.
    page_had_keyboard: bool,
    /// The swipe of two fingers across the sidebar that switches workspace.
    pub(crate) workspace_swipe: workspace_swipe::Swipe,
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
    /// A link's preview over the page, while it is open.
    link_preview: Option<link_preview::LinkPreview>,
    /// A picture of a chat, large over the window, while it is open.
    picture: Option<picture::Shown>,
    /// The window is hidden, pages and all, while it carries dragged tabs over a place a release
    /// would put them in instead (`tab_drag/carry.rs`).
    out_of_sight: bool,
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
    /// The start page's field asks the agent rather than searching (Search | Ask the agent).
    pub(crate) start_ask: bool,
    /// Where the tabs and the toolbar's parts were drawn, for the move between the layouts.
    pub(crate) flip: crate::chrome::flip::Flip,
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
    /// The tab whose page has the whole screen, and whether the window took the screen for it
    /// (`full_screen.rs`).
    #[cfg(not(target_os = "macos"))]
    page_full_screen: Option<(browser_core::TabId, bool)>,
    /// Highlights on the page that is open: what was painted, and where to scroll to.
    pub(crate) annotations: annotations::AnnotationState,
    /// Set when this window is a web app's: a site in a window of its own, with no tabs or toolbar.
    pub(crate) web_app: Option<web_app::WebAppMode>,
    /// The chats of the panel the Full Agent shows as its missions: a mission is a chat of the
    /// panel with a view of its own, not a run of its own (`sidebar/full_view.rs`).
    pub(crate) full: crate::sidebar::FullMissions,
    pub(crate) page_focus: FocusHandle,
    pub(crate) error: Option<SharedString>,
    session_file: Option<PathBuf>,
    closing: bool,
    /// A Google sign-in for the Sid account, running in a tab of this window.
    account_google: Option<settings::AccountGoogle>,
    /// Settings > Connected Apps: the check of the sign-ins under way, and a sign-in tab it watches.
    connections: settings::Connections,
    /// A server's sign-in, running in a tab of this window.
    mcp_sign_in: Option<settings::McpSignIn>,
    /// The picture of the account a sign-in used, on its way to the profile.
    account_picture: account_picture::AccountPicture,
    /// A sign-in this window asked for: once it is done, the window asks, as Chrome does, whether to turn on sync.
    ask_sync_after_sign_in: bool,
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
