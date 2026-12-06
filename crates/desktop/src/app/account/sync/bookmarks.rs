use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use account::{
    Collection, PlainRecord,
    schema::{BookmarkKind, BookmarkRecord, RecordIds, Schema},
};
use browser_core::{Bookmark, Link};

const MAX_DEPTH: usize = 32;

fn identity(record: &BookmarkRecord) -> (&'static str, &str) {
    match record.kind {
        BookmarkKind::Page => ("page", record.url.as_deref().unwrap_or_default()),
        BookmarkKind::Folder => ("folder", &record.title),
    }
}

pub(super) fn capture<'a>(
    bookmarks: &[Bookmark],
    ids: &RecordIds,
    previous: impl Iterator<Item = &'a PlainRecord>,
) -> Vec<PlainRecord> {
    let mut capture = Capture {
        ids,
        used: HashSet::new(),
        previous: previous
            .filter_map(|record| {
                Some((record.id.clone(), BookmarkRecord::from_record(record).ok()?))
            })
            .collect(),
        live_folders: HashSet::new(),
        records: Vec::new(),
    };
    folder_names(bookmarks, &mut capture.live_folders);
    capture.bookmarks(bookmarks, None, 0);
    capture.records
}

struct Capture<'a> {
    ids: &'a RecordIds,
    previous: BTreeMap<String, BookmarkRecord>,
    live_folders: HashSet<String>,
    used: HashSet<String>,
    records: Vec<PlainRecord>,
}

impl Capture<'_> {
    fn bookmarks(&mut self, entries: &[Bookmark], parent: Option<&str>, depth: usize) {
        if depth >= MAX_DEPTH {
            return;
        }
        for (position, bookmark) in entries.iter().enumerate() {
            match bookmark {
                Bookmark::Page(link) => self.page(link, position, parent),
                Bookmark::Folder {
                    title,
                    pages,
                    folders,
                } => {
                    let record = BookmarkRecord {
                        kind: BookmarkKind::Folder,
                        title: super::title(title),
                        url: None,
                        parent: parent.map(str::to_owned),
                        position: position as f64,
                        added_at: None,
                        visited_at: None,
                    };
                    let id = self.put(record);
                    for (position, page) in pages.iter().enumerate() {
                        self.page(page, position, Some(&id));
                    }
                    self.bookmarks(folders, Some(&id), depth + 1);
                }
            }
        }
    }

    fn page(&mut self, link: &Link, position: usize, parent: Option<&str>) {
        if !super::web_url(&link.url) {
            return;
        }
        let record = BookmarkRecord {
            kind: BookmarkKind::Page,
            title: super::title(&link.title),
            url: Some(link.url.clone()),
            parent: parent.map(str::to_owned),
            position: position as f64,
            added_at: None,
            visited_at: link.visited_at.map(|at| at.saturating_mul(1000)),
        };
        self.put(record);
    }

    fn put(&mut self, record: BookmarkRecord) -> String {
        let same_item = |old: &BookmarkRecord| identity(&record) == identity(old);
        let exact = self.matching(|old| same_item(old) && old.parent == record.parent);
        let moved_or_renamed = || {
            self.matching(same_item).or_else(|| {
                self.matching(|old| {
                    record.kind == BookmarkKind::Folder
                        && old.kind == BookmarkKind::Folder
                        && old.parent == record.parent
                        && old.position == record.position
                        && !self.live_folders.contains(&old.title)
                })
            })
        };
        let id = exact.or_else(moved_or_renamed).unwrap_or_else(|| {
            let (kind, key) = identity(&record);
            let parent = record.parent.as_deref().unwrap_or_default();
            // Matching content on devices joining for the first time gets a shared record id.
            let seed = format!("{kind}\0{parent}\0{key}");
            let mut id = self.ids.keyed(Collection::Bookmarks, &seed);
            for index in 1.. {
                if !self.used.contains(&id) && !self.previous.contains_key(&id) {
                    break;
                }
                id = self
                    .ids
                    .keyed(Collection::Bookmarks, &format!("{seed}\0{index}"));
            }
            id
        });
        self.used.insert(id.clone());
        if let Ok(record) = record.to_record(&id, 1) {
            self.records.push(record);
        }
        id
    }

    fn matching(&self, mut test: impl FnMut(&BookmarkRecord) -> bool) -> Option<String> {
        let mut found = self
            .previous
            .iter()
            .filter(|(id, old)| !self.used.contains(*id) && test(old))
            .map(|(id, _)| id.clone());
        let one = found.next()?;
        found.next().is_none().then_some(one)
    }
}

fn folder_names(entries: &[Bookmark], names: &mut HashSet<String>) {
    for entry in entries {
        if let Bookmark::Folder { title, folders, .. } = entry {
            names.insert(super::title(title));
            folder_names(folders, names);
        }
    }
}

pub(super) fn materialize(records: &[PlainRecord], previous: &[Bookmark]) -> Vec<Bookmark> {
    let mut items: BTreeMap<_, _> = records
        .iter()
        .filter_map(|record| Some((record.id.clone(), BookmarkRecord::from_record(record).ok()?)))
        .collect();

    let detached: Vec<_> = items
        .keys()
        .filter(|id| {
            let mut parents = BTreeSet::new();
            let mut next = Some(id.as_str());
            while let Some(id) = next {
                if !parents.insert(id) || parents.len() > MAX_DEPTH {
                    return true;
                }
                let item = &items[id];
                next = item.parent.as_deref();
                if next.is_some_and(|parent| {
                    items
                        .get(parent)
                        .is_none_or(|node| node.kind != BookmarkKind::Folder)
                }) {
                    return true;
                }
            }
            false
        })
        .cloned()
        .collect();
    for id in detached {
        items.get_mut(&id).unwrap().parent = None;
    }

    let mut children = BTreeMap::<_, Vec<_>>::new();
    for (id, item) in items {
        children
            .entry(item.parent.clone())
            .or_default()
            .push((id, item));
    }
    let mut original = HashMap::new();
    previous_links(previous, &mut original);
    let mut tree = build(&mut children, None, &original);
    preserve_local(previous, &mut tree);
    tree
}

fn previous_links<'a>(entries: &'a [Bookmark], links: &mut HashMap<&'a str, &'a Link>) {
    for entry in entries {
        match entry {
            Bookmark::Page(link) => {
                links.insert(&link.url, link);
            }
            Bookmark::Folder { pages, folders, .. } => {
                links.extend(pages.iter().map(|link| (link.url.as_str(), link)));
                previous_links(folders, links);
            }
        }
    }
}

fn build(
    children: &mut BTreeMap<Option<String>, Vec<(String, BookmarkRecord)>>,
    parent: Option<String>,
    previous: &HashMap<&str, &Link>,
) -> Vec<Bookmark> {
    let Some(mut items) = children.remove(&parent) else {
        return Vec::new();
    };
    items.sort_by(|a, b| {
        a.1.position
            .total_cmp(&b.1.position)
            .then_with(|| a.0.cmp(&b.0))
    });
    items
        .into_iter()
        .filter_map(|(id, item)| {
            let title = super::title(&item.title);
            Some(match item.kind {
                BookmarkKind::Page => {
                    let url = item.url?;
                    if !super::web_url(&url) {
                        return None;
                    }
                    let mut link = previous
                        .get(url.as_str())
                        .map_or_else(|| Link::new(&title, &url), |entry| (*entry).clone());
                    link.title = title;
                    link.visited_at = item.visited_at.map(|time| time / 1000);
                    Bookmark::Page(link)
                }
                BookmarkKind::Folder => {
                    let mut pages = Vec::new();
                    let mut folders = Vec::new();
                    for child in build(children, Some(id), previous) {
                        match child {
                            Bookmark::Page(page) => pages.push(page),
                            folder => folders.push(folder),
                        }
                    }
                    Bookmark::Folder {
                        title,
                        pages,
                        folders,
                    }
                }
            })
        })
        .collect()
}

fn preserve_local(previous: &[Bookmark], records: &mut Vec<Bookmark>) {
    for item in previous {
        match item {
            Bookmark::Page(link) if !super::web_url(&link.url) => records.push(item.clone()),
            Bookmark::Page(_) => {}
            Bookmark::Folder {
                title,
                pages,
                folders,
            } => {
                let local_only = pages
                    .iter()
                    .filter(|link| !super::web_url(&link.url))
                    .cloned();
                if let Some(Bookmark::Folder {
                    pages: next_pages,
                    folders: next_folders,
                    ..
                }) = records.iter_mut().find(
                    |item| matches!(item, Bookmark::Folder { title: name, .. } if name == title),
                ) {
                    next_pages.extend(local_only);
                    preserve_local(folders, next_folders);
                } else {
                    let pages: Vec<_> = local_only.collect();
                    let mut next_folders = Vec::new();
                    preserve_local(folders, &mut next_folders);
                    if !pages.is_empty() || !next_folders.is_empty() {
                        records.push(Bookmark::Folder {
                            title: title.clone(),
                            pages,
                            folders: next_folders,
                        });
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::account::tests::sample_account;

    #[test]
    fn nested_bookmark_moves_keep_the_record_id() {
        let ids = sample_account().record_ids();
        let link = Link::new("Link to move", "https://sid.example/");
        let folder = |pages| Bookmark::Folder {
            title: "Read".into(),
            pages,
            folders: Vec::new(),
        };
        let initial = [Bookmark::Page(link.clone()), folder(Vec::new())];
        let first = capture(&initial, &ids, std::iter::empty());
        let moved = [folder(vec![link])];
        let next = capture(&moved, &ids, first.iter());
        assert_eq!(next[1].id, first[0].id);
        assert_eq!(materialize(&next, &initial), moved);
    }

    #[test]
    fn an_orphaned_page_survives_a_folder_tombstone() {
        let ids = sample_account().record_ids();
        let page = Link::new("Page", "https://sid.example/");
        let tree = [Bookmark::Folder {
            title: "Folder".into(),
            pages: vec![page.clone()],
            folders: vec![],
        }];
        let records = capture(&tree, &ids, std::iter::empty());
        assert_eq!(materialize(&records[1..], &tree), [Bookmark::Page(page)]);
    }
}
