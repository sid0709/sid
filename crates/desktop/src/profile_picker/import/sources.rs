mod arc;
mod html;

mod bookmarks;
mod database;
mod discover;
mod favicons;

use std::{
    fs,
    io::{self, BufReader},
    path::{Path, PathBuf},
};

use browser_core::{Bookmark, Link};
use rusqlite::{Connection, OpenFlags};
use serde_json::Value;

use bookmarks::{DEEPEST, folder, read_bookmarks};
use database::{firefox_bookmarks, read_history};
pub(crate) use database::{open_json, snapshot};
pub(crate) use discover::{chromium_profile, discover};

#[derive(Clone, Copy)]
pub(super) enum Format {
    Chromium,
    Safari,
    /// Bookmarks and history both live in the profile's places.sqlite.
    Firefox,
    /// Arc's pinned tabs and Favorites, from `StorableSidebar.json`; it holds no history.
    Arc,
}

#[derive(Clone)]
pub(crate) struct Source {
    pub(crate) name: String,
    format: Format,
    pub(crate) bookmarks: Option<PathBuf>,
    pub(super) history: Option<PathBuf>,
}

pub(crate) struct Imported {
    pub(crate) name: String,
    /// The bookmarks with their folders.
    pub(crate) bookmarks: Vec<Bookmark>,
    pub(crate) history: Vec<Link>,
    /// The bookmarked pages' icons as PNG, by address, where the browser keeps them.
    pub(crate) icons: Vec<(String, Vec<u8>)>,
    pub(crate) errors: Vec<String>,
}

impl Source {
    pub(crate) fn from_file(path: PathBuf) -> Self {
        let safari = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("plist"));
        if path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("places.sqlite"))
        {
            return Self {
                name: "Firefox".into(),
                format: Format::Firefox,
                bookmarks: Some(path.clone()),
                history: Some(path),
            };
        }
        if path
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("StorableSidebar.json"))
        {
            return Self {
                name: "Arc".into(),
                format: Format::Arc,
                bookmarks: Some(path),
                history: None,
            };
        }
        let (format, name) = if safari {
            (Format::Safari, "Safari")
        } else if html::is_export(&path) {
            (Format::Chromium, "Imported bookmarks")
        } else {
            (Format::Chromium, "Chrome")
        };
        Self {
            name: name.to_owned(),
            format,
            bookmarks: Some(path),
            history: None,
        }
    }

    pub(crate) fn read(self, bookmarks: bool, history: bool) -> Imported {
        let mut errors = Vec::new();
        let bookmarks = self
            .bookmarks
            .as_deref()
            .filter(|_| bookmarks)
            .map(|path| read_bookmarks(path, self.format))
            .unwrap_or_else(|| Ok(Vec::new()))
            .unwrap_or_else(|error| {
                errors.push(format!("Bookmarks: {error}"));
                Vec::new()
            });
        let history = self
            .history
            .as_deref()
            .filter(|_| history)
            .map(|path| read_history(path, self.format))
            .unwrap_or_else(|| Ok(Vec::new()))
            .unwrap_or_else(|error| {
                errors.push(format!("History: {error}"));
                Vec::new()
            });
        let icons = match (self.format, self.bookmarks.as_deref()) {
            (Format::Chromium, Some(file)) => favicons::beside(file, &bookmarks),
            _ => Vec::new(),
        };
        Imported {
            name: self.name,
            bookmarks,
            history,
            icons,
            errors,
        }
    }
}

#[cfg(test)]
mod tests;
