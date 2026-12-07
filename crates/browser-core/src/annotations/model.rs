//! The annotation types, their limits and the key a page is kept under.

use super::*;

/// Annotations on one page, and on all pages.
pub const MAX_PER_PAGE: usize = 200;
pub const MAX_PAGES: usize = 2_000;
/// The text kept before and after a highlight, in UTF-16 units.
pub const CONTEXT: usize = 32;
/// The longest a highlight and a note may be, in characters.
pub const LONGEST_EXACT: usize = 2_000;
pub const LONGEST_NOTE: usize = 4_000;
pub(super) const LONGEST_TITLE: usize = 400;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HighlightColor {
    #[default]
    Yellow,
    Green,
    Blue,
    Pink,
}

impl HighlightColor {
    /// Each colour: its value in a form and its name.
    pub const OPTIONS: [(Self, &'static str, &'static str); 4] = [
        (Self::Yellow, "yellow", "Yellow"),
        (Self::Green, "green", "Green"),
        (Self::Blue, "blue", "Blue"),
        (Self::Pink, "pink", "Pink"),
    ];

    pub fn key(self) -> &'static str {
        Self::OPTIONS
            .into_iter()
            .find(|(color, _, _)| *color == self)
            .map_or("yellow", |(_, key, _)| key)
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::OPTIONS
            .into_iter()
            .find(|(_, word, _)| *word == key)
            .map(|(color, _, _)| color)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Annotation {
    /// Unique among all the annotations of the profile.
    pub id: u64,
    /// The text that was highlighted, as the page script reads the page.
    pub exact: String,
    /// The text just before it and just after it, to tell it from the same words elsewhere.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub prefix: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub suffix: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(default)]
    pub color: HighlightColor,
    /// When it was made, in seconds since 1970.
    #[serde(default)]
    pub created_at: u64,
}

/// What was annotated on one page.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageAnnotations {
    /// The page's address without its fragment (`page_key`).
    pub url: String,
    /// Its title when the first annotation was made.
    pub title: String,
    pub items: Vec<Annotation>,
}

/// Every page's annotations, in the profile. Never kept for a private window.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Annotations {
    pub pages: Vec<PageAnnotations>,
    pub(super) next_id: u64,
}

/// A page's address as its annotations are kept under it: the web address without its fragment;
/// none for anything that is not a web page.
pub fn page_key(address: &str) -> Option<String> {
    let mut url = Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") || !url.has_host() {
        return None;
    }
    url.set_fragment(None);
    Some(url.into())
}

pub(super) fn clipped(text: &str, longest: usize) -> String {
    text.trim().chars().take(longest).collect()
}

/// The text kept as a quote: a run of white space is one space, as the page script reads it.
pub(super) fn quote(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
