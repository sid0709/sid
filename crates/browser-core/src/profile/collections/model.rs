//! The collection constants and what a clip and a collection are.

use super::*;

/// The titles the top-level folder is recognised by: English, and Korean for a profile made in
/// Korean. A new one is made with the title of the language of Sid's screens.
pub const ROOT_TITLES: [&str; 2] = ["Collections", "컬렉션"];
/// Collections in all, and items in a collection.
pub const MAX_COLLECTIONS: usize = 100;
pub const MAX_ITEMS: usize = 500;
/// The longest a collection's name, a clipped text and a note may be, in characters.
pub const LONGEST_NAME: usize = 120;
pub const LONGEST_TEXT: usize = 20_000;
pub const LONGEST_NOTE: usize = 4_000;
pub(super) const LONGEST_TITLE: usize = 400;
pub(super) const LONGEST_ADDRESS: usize = 4096;

/// What was clipped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipKind {
    /// A page, with a note.
    #[default]
    Page,
    /// Text selected on a page.
    Text,
    /// A picture of a page.
    Image,
}

impl ClipKind {
    pub fn key(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Text => "text",
            Self::Image => "image",
        }
    }
}

/// What a `Link` of a collection carries besides the page it came from.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Clip {
    pub kind: ClipKind,
    /// The selected text, for a text clip.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// The address of the picture, for an image clip.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub image: String,
    /// What the person wrote about it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    /// When it was added, in seconds since 1970.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_at: Option<u64>,
}

impl Link {
    /// What the link is: a plain bookmark is a page.
    pub fn clip_kind(&self) -> ClipKind {
        self.clip.as_ref().map_or(ClipKind::Page, |clip| clip.kind)
    }

    /// What was written about it, if anything.
    pub fn note(&self) -> &str {
        self.clip.as_ref().map_or("", |clip| clip.note.as_str())
    }
}

/// A collection and what it holds, as the Collections page lists them.
#[derive(Clone, Copy, Debug)]
pub struct Collection<'a> {
    /// Its place among the collections.
    pub index: usize,
    pub title: &'a str,
    pub items: &'a [Link],
}
