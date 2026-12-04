#![forbid(unsafe_code)]

mod engine;
mod internal;
mod omnibox;
mod preferences;
mod profile;
mod profiles;

mod session;
mod tabs;

pub use engine::{
    BrowserShortcut, EditCommand, EngineEvent, Navigation, NavigationCommand, PageMenu,
    PermissionPrompt,
};
pub use internal::{
    BuiltinGroup, BuiltinPage, CHROMIUM_EMBEDDED_PAGES, InternalUrl, Route, builtin_pages, route,
};
pub use omnibox::{
    NEW_TAB, navigation_address, resolve_address, resolve_address_with_search, resolve_web_address,
    search_address, web_address,
};
pub use preferences::{
    AgentNote, AgentPreferences, AutofillPreferences, BrowserPreferences, DiaryEntry,
    DownloadPreferences, RunOutcome, RuntimePreferences, SecureDns, SitePermission,
    SitePreferences, SiteRule, SiteSearch, WebPreferences, site_origin,
};
pub use profile::{Bookmark, BookmarkBar, Link, Profile, ProfileTransfer, SearchEngine};
pub use profiles::{ProfileDirectory, ProfileIdentity};

pub use session::Session;
pub use tabs::{Tab, TabId, Tabs};
