#![forbid(unsafe_code)]

mod calc;
mod download_safety;
mod engine;
mod internal;
mod key_chord;
mod omnibox;
mod preferences;
mod profile;
mod profiles;
mod proxy;

mod session;
mod shield_report;
mod tabs;
mod text_fragment;
mod tracking;
mod url_filter;

pub use calc::instant_answer;
pub use download_safety::{DownloadWarning, download_warning};
pub use engine::{
    BrowserShortcut, EditCommand, EngineEvent, LinkTarget, Navigation, NavigationCommand,
    PageMedia, PageMenu, PermissionPrompt,
};
pub use internal::{
    BuiltinGroup, BuiltinPage, CHROMIUM_EMBEDDED_PAGES, InternalUrl, Route, builtin_pages, route,
};
pub use key_chord::{KeyChord, REMAPPABLE, Remappable};
pub use omnibox::{
    NEW_TAB, navigation_address, resolve_address, resolve_address_with_search, resolve_web_address,
    search_address, web_address,
};
pub use preferences::{
    AUTOMATIC_DOWNLOAD_TYPES, AgentNote, AgentPreferences, AgentSettings, AgentViewMode,
    AnswerDepth, AutofillPreferences, BrowserPreferences, DEFAULT_AGENT_MODEL, DiaryEntry,
    DownloadPreferences, InactiveSearch, LassoHotkey, LassoMode, LassoPreferences, LassoShortcut,
    ManagedPolicy, PerformancePreferences, RunOutcome, RuntimePreferences, SecureDns,
    ShieldPreferences, SitePermission, SitePreferences, SiteRule, SiteSearch, StartMotion,
    TRANSLATION_LANGUAGES, ThemeTint, TintColor, ToolbarButtons, USER_AGENTS, UiLanguage,
    WebPreferences, automatic_download_type, model_id, remote_debugging_port, shield_host,
    site_origin, translation_language, valid_time_zone, valid_user_agent,
};
pub use profile::{
    Bookmark, BookmarkBar, HISTORY_LIMIT, Link, Profile, ProfileFiles, ProfileTransfer,
    SearchEngine, Theme, bookmark_tree, bookmarks_html,
};
pub use profiles::{ProfileDirectory, ProfileIdentity};
pub use proxy::{ProxyKind, ProxySettings};

pub use session::Session;
pub use shield_report::{REPORT_DAYS, ShieldDay, ShieldReport};
pub use tabs::{
    CONTAINERS, ClosedEntry, ClosedRecord, ClosedTab, GroupColor, SavedGroup, Tab, TabId, Tabs,
    container_color,
};
pub use text_fragment::text_fragment_link;
pub use tracking::clean_link;
pub use url_filter::UrlFilter;
