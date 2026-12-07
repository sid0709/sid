//! Collections in the window: what the Collections page asks for (a collection made, renamed,
//! deleted or reordered, an item edited, moved or removed, a file written, text copied), and what
//! the page menu adds. The model is `browser_core::collections`; the collections live in the
//! bookmarks, so a change is saved like any other change to them.

mod actions;
mod edit;
#[cfg(test)]
mod tests;

use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use browser_core::collections;
use gpui::{ClipboardItem, Context, Window};

use super::BrowserWindow;


pub(crate) use self::edit::CollectionEdit;

/// The files a collection can be exported to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ExportFormat {
    Markdown,
    Html,
    Csv,
}

impl ExportFormat {
    fn parse(word: &str) -> Option<Self> {
        match word {
            "markdown" => Some(Self::Markdown),
            "html" => Some(Self::Html),
            "csv" => Some(Self::Csv),
            _ => None,
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Html => "html",
            Self::Csv => "csv",
        }
    }
}

/// What the page menu clips.
pub(crate) enum Clipping {
    /// The page that is open.
    Page,
    /// A link on it, by its address.
    Link(String),
    /// The text selected on it.
    Selection(String),
    /// A picture on it, by its address.
    Image(String),
}

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs())
}

/// A file name that is safe on every system, from a collection's name.
fn file_stem(name: &str) -> String {
    let stem: String = name
        .chars()
        .map(|character| {
            if character.is_control() || "/\\:*?\"<>|".contains(character) {
                '_'
            } else {
                character
            }
        })
        .collect();
    let stem = stem.trim().trim_matches('.');
    if stem.is_empty() {
        "Sid collection".to_owned()
    } else {
        stem.chars().take(80).collect()
    }
}
