//! Bookmark and history records.

use super::*;

// ---- bookmarks ---------------------------------------------------------------------------------------------

/// A bookmark or a folder. The tree of `browser-core` (`Bookmark::Page`, `Bookmark::Folder`) becomes a flat list
/// with `parent` and `position`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BookmarkRecord {
    pub kind: BookmarkKind,
    pub title: String,
    /// The address of a page; absent for a folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The record id of the folder it is in; absent at the top level.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    /// Order among its siblings. Fractions let a move put an item between two others without rewriting them.
    #[serde(default)]
    pub position: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added_at: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visited_at: Option<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BookmarkKind {
    Page,
    Folder,
}

impl Schema for BookmarkRecord {
    const COLLECTION: Collection = Collection::Bookmarks;
}

impl BookmarkRecord {
    /// What makes two bookmarks the same item when a device first joins: the address in the same folder, or a
    /// folder's name in the same place. The store uses it to drop duplicates instead of syncing them twice.
    pub fn first_merge_key(&self) -> String {
        let place = self.parent.as_deref().unwrap_or("");
        match (&self.kind, &self.url) {
            (BookmarkKind::Page, Some(url)) => {
                format!("page\u{1f}{}\u{1f}{place}", url.to_lowercase())
            }
            _ => format!("folder\u{1f}{}\u{1f}{place}", self.title.to_lowercase()),
        }
    }
}

// ---- history -----------------------------------------------------------------------------------------------

/// One visited page; one record a page (the id is keyed by the address).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryRecord {
    pub url: String,
    pub title: String,
    /// The latest visit, Unix milliseconds.
    pub last_visit: u64,
    #[serde(default = "one")]
    pub visits: u32,
}

fn one() -> u32 {
    1
}

impl Schema for HistoryRecord {
    const COLLECTION: Collection = Collection::History;

    fn natural_key(&self) -> Option<String> {
        Some(self.url.clone())
    }
}

impl HistoryRecord {
    /// Both devices' view of a page as one: the latest visit, the larger count and the newer title. A store that
    /// meets a remote version of a page it also visited writes this instead of letting one side win.
    pub fn merged(&self, other: &Self) -> Self {
        let (newer, older) = if other.last_visit > self.last_visit {
            (other, self)
        } else {
            (self, other)
        };
        Self {
            url: newer.url.clone(),
            title: if newer.title.is_empty() {
                older.title.clone()
            } else {
                newer.title.clone()
            },
            last_visit: newer.last_visit,
            visits: self.visits.max(other.visits),
        }
    }
}
