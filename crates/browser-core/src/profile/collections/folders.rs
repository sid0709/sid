//! Finding, creating, renaming and moving collections among the bookmarks.

use super::*;

fn is_root(bookmark: &Bookmark) -> bool {
    matches!(bookmark, Bookmark::Folder { title, .. } if ROOT_TITLES.contains(&title.trim()))
}

/// Where the top-level folder of the collections is among the bookmarks.
pub fn root(bookmarks: &[Bookmark]) -> Option<usize> {
    bookmarks.iter().position(is_root)
}

fn folders(bookmarks: &[Bookmark]) -> &[Bookmark] {
    match root(bookmarks).map(|at| &bookmarks[at]) {
        Some(Bookmark::Folder { folders, .. }) => folders,
        _ => &[],
    }
}

fn folders_mut(bookmarks: &mut [Bookmark]) -> Option<&mut Vec<Bookmark>> {
    let at = root(bookmarks)?;
    match &mut bookmarks[at] {
        Bookmark::Folder { folders, .. } => Some(folders),
        Bookmark::Page(_) => None,
    }
}

/// Every collection, in order.
pub fn list(bookmarks: &[Bookmark]) -> Vec<Collection<'_>> {
    folders(bookmarks)
        .iter()
        .enumerate()
        .filter_map(|(index, folder)| match folder {
            Bookmark::Folder { title, pages, .. } => Some(Collection {
                index,
                title,
                items: pages,
            }),
            Bookmark::Page(_) => None,
        })
        .collect()
}

pub fn get(bookmarks: &[Bookmark], index: usize) -> Option<Collection<'_>> {
    list(bookmarks)
        .into_iter()
        .find(|collection| collection.index == index)
}

pub(super) fn pages_mut(bookmarks: &mut [Bookmark], index: usize) -> Option<&mut Vec<Link>> {
    match folders_mut(bookmarks)?.get_mut(index)? {
        Bookmark::Folder { pages, .. } => Some(pages),
        Bookmark::Page(_) => None,
    }
}

/// A collection's name as it is kept: trimmed, one line, at most `LONGEST_NAME` characters.
fn checked_name(name: &str) -> Option<String> {
    let name: String = name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(LONGEST_NAME)
        .collect();
    (!name.is_empty()).then_some(name)
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// A name no collection has yet: `base`, else `base 2`, `base 3` and so on.
pub fn unique_name(bookmarks: &[Bookmark], base: &str) -> String {
    let taken = |name: &str| {
        list(bookmarks)
            .iter()
            .any(|collection| same_name(collection.title, name))
    };
    if !taken(base) {
        return base.to_owned();
    }
    (2..)
        .map(|number| format!("{base} {number}"))
        .find(|name| !taken(name))
        .unwrap_or_else(|| base.to_owned())
}

/// Makes a collection called `name`, making the top-level folder first (called `root_title`)
/// when there is none. Its index; none when the name is empty or taken, or there are too many.
pub fn create(bookmarks: &mut Vec<Bookmark>, root_title: &str, name: &str) -> Option<usize> {
    let name = checked_name(name)?;
    if list(bookmarks).len() >= MAX_COLLECTIONS
        || list(bookmarks)
            .iter()
            .any(|collection| same_name(collection.title, &name))
    {
        return None;
    }
    if root(bookmarks).is_none() {
        bookmarks.push(Bookmark::Folder {
            title: root_title.to_owned(),
            pages: Vec::new(),
            folders: Vec::new(),
        });
    }
    let folders = folders_mut(bookmarks)?;
    folders.push(Bookmark::Folder {
        title: name,
        pages: Vec::new(),
        folders: Vec::new(),
    });
    Some(folders.len() - 1)
}

pub fn rename(bookmarks: &mut [Bookmark], index: usize, name: &str) -> bool {
    let Some(name) = checked_name(name) else {
        return false;
    };
    if list(bookmarks)
        .iter()
        .any(|collection| collection.index != index && same_name(collection.title, &name))
    {
        return false;
    }
    match folders_mut(bookmarks).and_then(|folders| folders.get_mut(index)) {
        Some(Bookmark::Folder { title, .. }) => {
            *title = name;
            true
        }
        _ => false,
    }
}

/// Removes a collection with what it holds. The top-level folder stays, empty.
pub fn delete(bookmarks: &mut [Bookmark], index: usize) -> bool {
    match folders_mut(bookmarks) {
        Some(folders) if index < folders.len() => {
            folders.remove(index);
            true
        }
        _ => false,
    }
}

/// Moves a collection to another place among them.
pub fn move_collection(bookmarks: &mut [Bookmark], from: usize, to: usize) -> bool {
    match folders_mut(bookmarks) {
        Some(folders) if from < folders.len() && to < folders.len() => {
            let moved = folders.remove(from);
            folders.insert(to, moved);
            true
        }
        _ => false,
    }
}
