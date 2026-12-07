//! Arc keeps its Favorites and each space's pinned tabs in `StorableSidebar.json`, not in a
//! Chromium bookmarks file (its history is in the usual Chromium profile).
//!
//! `sidebar.containers` holds one object with an `items` list: every sidebar item, as objects
//! with plain id strings standing between them. A tab carries `data.tab.savedURL`; a folder
//! carries `data.list`; the rest are containers whose `childrenIds` give the order. A space names
//! its pinned container in `containerIDs` (`["pinned", "<id>", "unpinned", "<id>"]`), and the
//! Favorites are the ids in `topApps.containerIDs`.
//!
//! The layout is read as others describe Arc's file and was not checked against an install, so
//! this reader is lenient: whatever does not fit is left out instead of failing the import.

use std::{collections::HashMap, io, path::Path};

use browser_core::{Bookmark, Link};
use serde_json::Value;

use super::{DEEPEST, folder, open_json};

type Items<'a> = HashMap<&'a str, &'a Value>;

pub(super) fn read(path: &Path) -> io::Result<Vec<Bookmark>> {
    Ok(parse(&open_json(path)?))
}

fn parse(root: &Value) -> Vec<Bookmark> {
    let Some(sidebar) = root["sidebar"]["containers"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|container| container["items"].is_array())
    else {
        return Vec::new();
    };
    let items: Items<'_> = sidebar["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| Some((item["id"].as_str()?, item)))
        .collect();
    let mut entries = Vec::new();
    let favorites: Vec<Bookmark> = strings(&sidebar["topApps"]["containerIDs"])
        .flat_map(|id| children(id, &items, 0))
        .collect();
    entries.extend(folder("Favorites", favorites));
    for (number, space) in sidebar["spaces"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|space| space.is_object())
        .enumerate()
    {
        let title = space["title"]
            .as_str()
            .filter(|title| !title.is_empty())
            .map_or_else(|| format!("Space {}", number + 1), str::to_owned);
        let pinned: Vec<Bookmark> = after(&space["containerIDs"], "pinned")
            .map(|id| children(id, &items, 0))
            .unwrap_or_default();
        entries.extend(folder(&title, pinned));
    }
    entries
}

/// The strings of a list that mixes strings with objects.
fn strings(list: &Value) -> impl Iterator<Item = &str> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

/// The string right after `label` in a list of labels and ids.
fn after<'a>(list: &'a Value, label: &str) -> Option<&'a str> {
    let mut all = strings(list);
    all.by_ref().find(|entry| *entry == label)?;
    all.next()
}

/// What an item holds, in its order: a tab becomes a page, a folder a folder, and a container
/// gives its children as they are.
fn children(id: &str, items: &Items<'_>, depth: usize) -> Vec<Bookmark> {
    if depth >= DEEPEST {
        return Vec::new();
    }
    let Some(item) = items.get(id) else {
        return Vec::new();
    };
    strings(&item["childrenIds"])
        .flat_map(|child| entry(child, items, depth + 1))
        .collect()
}

fn entry(id: &str, items: &Items<'_>, depth: usize) -> Vec<Bookmark> {
    let Some(item) = items.get(id) else {
        return Vec::new();
    };
    let title = item["title"].as_str().filter(|title| !title.is_empty());
    let data = &item["data"];
    if let Some(url) = data["tab"]["savedURL"].as_str() {
        let title = title
            .or_else(|| data["tab"]["savedTitle"].as_str().filter(|t| !t.is_empty()))
            .unwrap_or(url);
        return vec![Bookmark::Page(Link::new(title, url))];
    }
    let inside = children(id, items, depth);
    if data["list"].is_object() {
        folder(title.unwrap_or("Folder"), inside)
            .into_iter()
            .collect()
    } else {
        inside
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn sample() -> Value {
        json!({
            "sidebar": { "containers": [
                { "global": {} },
                {
                    "topApps": { "containerIDs": [ { "default": true }, "fav" ] },
                    "spaces": [
                        "s1",
                        { "id": "s1", "title": "Work", "containerIDs": ["pinned", "work", "unpinned", "today"] },
                        "s2",
                        { "id": "s2", "containerIDs": ["pinned", "empty"] }
                    ],
                    "items": [
                        "fav", { "id": "fav", "childrenIds": ["mail"] },
                        "mail", { "id": "mail", "parentID": "fav", "title": null,
                            "data": { "tab": { "savedURL": "https://mail.example/", "savedTitle": "Mail" } } },
                        "work", { "id": "work", "childrenIds": ["docs", "dir"] },
                        "docs", { "id": "docs", "title": "Team docs",
                            "data": { "tab": { "savedURL": "https://docs.example/", "savedTitle": "Docs" } } },
                        "dir", { "id": "dir", "title": "Projects", "data": { "list": {} }, "childrenIds": ["plan"] },
                        "plan", { "id": "plan", "data": { "tab": { "savedURL": "https://plan.example/" } } },
                        "today", { "id": "today", "childrenIds": ["tab"] },
                        "tab", { "id": "tab", "data": { "tab": { "savedURL": "https://today.example/" } } },
                        "empty", { "id": "empty", "childrenIds": [] }
                    ]
                }
            ] }
        })
    }

    #[test]
    fn favorites_and_pinned_tabs_become_folders() {
        let entries = parse(&sample());
        assert_eq!(
            entries.len(),
            2,
            "empty spaces leave no folder: {entries:?}"
        );
        let Bookmark::Folder { title, pages, .. } = &entries[0] else {
            panic!("favorites first")
        };
        assert_eq!(title, "Favorites");
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].title, "Mail");
        let Bookmark::Folder {
            title,
            pages,
            folders,
        } = &entries[1]
        else {
            panic!("the space next")
        };
        assert_eq!(title, "Work");
        // A tab keeps the name the person gave it; unpinned tabs are not bookmarks.
        assert_eq!(pages.len(), 1);
        assert_eq!(pages[0].title, "Team docs");
        let Bookmark::Folder { title, pages, .. } = &folders[0] else {
            panic!("the nested folder")
        };
        assert_eq!(title, "Projects");
        assert_eq!(pages[0].title, "https://plan.example/");
    }

    #[test]
    fn a_file_in_another_layout_imports_nothing() {
        assert!(parse(&json!({})).is_empty());
        assert!(parse(&json!({ "sidebar": { "containers": [ { "items": 3 } ] } })).is_empty());
        assert!(
            parse(&json!({ "sidebar": { "containers": [ { "items": ["a", { "id": "a" }] } ] } }))
                .is_empty()
        );
    }
}
