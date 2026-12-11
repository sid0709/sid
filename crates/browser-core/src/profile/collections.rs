//! Collections: named sets of pages, text snippets and pictures, each with a note. There is one
//! storage model, the bookmarks: a collection is a folder inside one top-level folder called
//! "Collections", and an item is a `Link` whose `clip` says what was clipped. A page with no clip
//! is a plain bookmark, so the bookmark manager, the HTML export, the transfer between profiles
//! and the phones' library all carry collections without knowing about them. Renaming the top
//! folder only turns the collections into ordinary bookmark folders: nothing is lost.

use serde::{Deserialize, Serialize};

use super::{Bookmark, Link};
use crate::{NEW_TAB, web_address};
mod export;
mod folders;
mod items;
mod model;
#[cfg(test)]
mod tests;

pub use export::*;
pub use folders::*;
pub use items::*;
pub use model::*;
