//! Reads the bookmarks of each kind of browser, with their folders.

use super::*;

pub(super) fn read_bookmarks(path: &Path, format: Format) -> io::Result<Vec<Bookmark>> {
    if html::is_export(path) {
        return html::read(path);
    }
    match format {
        Format::Arc => arc::read(path),
        Format::Firefox => {
            let copy = snapshot(path)?;
            firefox_bookmarks(&copy.1).map_err(io::Error::other)
        }
        Format::Chromium => {
            let value: Value = open_json(path)?;
            let roots = value["roots"]
                .as_object()
                .ok_or_else(|| io::Error::other("Choose a Chrome Bookmarks file"))?;
            // The bar's bookmarks at the top; the other roots as folders of their own.
            let mut entries = roots
                .get("bookmark_bar")
                .map(|bar| chromium_children(bar, 0))
                .unwrap_or_default();
            for (key, title) in [("other", "Other Bookmarks"), ("synced", "Mobile Bookmarks")] {
                if let Some(root) = roots.get(key) {
                    entries.extend(folder(title, chromium_children(root, 0)));
                }
            }
            Ok(entries)
        }
        Format::Safari => {
            let value = plist::Value::from_file(path).map_err(io::Error::other)?;
            let mut entries = Vec::new();
            for child in value
                .as_dictionary()
                .and_then(|root| root.get("Children"))
                .and_then(plist::Value::as_array)
                .into_iter()
                .flatten()
            {
                let Some(node) = child.as_dictionary() else {
                    continue;
                };
                let title = node.get("Title").and_then(plist::Value::as_string);
                match title {
                    // The reading list is not bookmarks.
                    Some("com.apple.ReadingList") => {}
                    Some("BookmarksBar") => entries.extend(safari_children(node, 0)),
                    Some("BookmarksMenu") => {
                        entries.extend(folder("Bookmarks Menu", safari_children(node, 0)))
                    }
                    _ => entries.extend(safari_entry(child, 0)),
                }
            }
            Ok(entries)
        }
    }
}

/// Folders as deep as this are read; deeper ones are left out.
pub(super) const DEEPEST: usize = 12;

/// A folder of `entries`, when it holds any.
pub(super) fn folder(title: &str, entries: Vec<Bookmark>) -> Option<Bookmark> {
    let (pages, folders): (Vec<_>, Vec<_>) = entries
        .into_iter()
        .partition(|entry| matches!(entry, Bookmark::Page(_)));
    let pages: Vec<Link> = pages
        .into_iter()
        .filter_map(|entry| match entry {
            Bookmark::Page(page) => Some(page),
            Bookmark::Folder { .. } => None,
        })
        .collect();
    (!pages.is_empty() || !folders.is_empty()).then(|| Bookmark::Folder {
        title: title.to_owned(),
        pages,
        folders,
    })
}

fn chromium_children(node: &Value, depth: usize) -> Vec<Bookmark> {
    if depth >= DEEPEST {
        return Vec::new();
    }
    node["children"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|child| {
            if let Some(url) = child["url"].as_str() {
                return Some(Bookmark::Page(Link::new(
                    child["name"].as_str().unwrap_or(url),
                    url,
                )));
            }
            let title = child["name"].as_str().unwrap_or("Folder");
            folder(title, chromium_children(child, depth + 1))
        })
        .collect()
}

fn safari_children(node: &plist::Dictionary, depth: usize) -> Vec<Bookmark> {
    if depth >= DEEPEST {
        return Vec::new();
    }
    node.get("Children")
        .and_then(plist::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|child| safari_entry(child, depth + 1))
        .collect()
}

fn safari_entry(value: &plist::Value, depth: usize) -> Option<Bookmark> {
    let node = value.as_dictionary()?;
    if let Some(url) = node.get("URLString").and_then(plist::Value::as_string) {
        let title = node
            .get("URIDictionary")
            .and_then(plist::Value::as_dictionary)
            .and_then(|uri| uri.get("title"))
            .and_then(plist::Value::as_string);
        return Some(Bookmark::Page(Link::new(title.unwrap_or(url), url)));
    }
    let title = node
        .get("Title")
        .and_then(plist::Value::as_string)
        .unwrap_or("Folder");
    folder(title, safari_children(node, depth))
}
