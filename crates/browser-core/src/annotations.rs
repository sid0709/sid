//! Highlights and notes on web pages, kept in the profile and found again on the page by the
//! text they cover. An annotation is a W3C-style text-quote selector: the exact text, and some of
//! the text before and after it. The page script reads the text of the page in a fixed way and
//! the matching happens here, on that text, in UTF-16 units: the units the script counts in, so an
//! offset found here is an offset in the page. The text is found as it was written; when the page
//! has changed since, a bounded fuzzy search finds the nearest text that is still close.

use serde::{Deserialize, Serialize};
use url::Url;

mod export;
mod matching;
mod model;
mod store;
#[cfg(test)]
mod tests;

pub use export::*;
pub use matching::*;
pub use model::*;
