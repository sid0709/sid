#![forbid(unsafe_code)]

mod engine;
mod internal;
mod omnibox;
mod profile;
mod profiles;

mod session;
mod tabs;

pub use engine::{
    BrowserShortcut, EditCommand, EngineEvent, Navigation, NavigationCommand, PageMenu,
};
pub use internal::{
    BuiltinAlias, BuiltinGroup, BuiltinPage, CHROMIUM_DEBUG_PATHS, CHROMIUM_EMBEDDED_PAGES,
    InternalUrl, Route, builtin_aliases, builtin_pages, route,
};
pub use omnibox::{
    NEW_TAB, navigation_address, resolve_address, resolve_address_with_search, resolve_web_address,
    web_address,
};
pub use profile::{Bookmark, BookmarkBar, Link, Profile, SearchEngine, SitePreferences, SiteRule};
pub use profiles::{ProfileDirectory, ProfileIdentity};

pub use session::Session;
pub use tabs::{Tab, TabId, Tabs};
