#![forbid(unsafe_code)]

mod engine;
mod omnibox;
mod profile;
mod profiles;

mod session;
mod tabs;

pub use engine::{
    BrowserShortcut, EditCommand, EngineEvent, Navigation, NavigationCommand, PageMenu,
};
pub use omnibox::{NEW_TAB, resolve_address, resolve_address_with_search, web_address};
pub use profile::{Bookmark, BookmarkBar, Link, Profile};
pub use profiles::{ProfileDirectory, ProfileIdentity};

pub use session::Session;
pub use tabs::{Tab, TabId, Tabs};
