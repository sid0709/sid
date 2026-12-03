#![forbid(unsafe_code)]

mod engine;
mod omnibox;
mod profile;

mod session;
mod tabs;

pub use engine::{BrowserShortcut, EngineEvent, Navigation, NavigationCommand};
pub use omnibox::{NEW_TAB, resolve_address, web_address};
pub use profile::{Bookmark, BookmarkBar, Link, Profile};

pub use session::Session;
pub use tabs::{Tab, TabId, Tabs};
