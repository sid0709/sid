//! The list as the page shows it: folders and entries, filtered by words.

use std::collections::{HashMap, HashSet};

use crate::{
    entry::Entry,
    names::parts,
    text::{fold, key, natural_cmp},
};

/// The entries that every word of `query` is in (their path, memo or open words), or all of them
/// when there is no query.
pub fn matching<'a>(entries: &'a [Entry], query: &str) -> Vec<&'a Entry> {
    let words: Vec<String> = query
        .split(' ')
        .filter(|word| !word.is_empty())
        .map(fold)
        .collect();
    entries
        .iter()
        .filter(|entry| {
            if words.is_empty() {
                return true;
            }
            let open = if entry.private { "" } else { &entry.text };
            let haystack = fold(&format!("{}\n{}\n{open}", entry.path, entry.memo));
            words.iter().all(|word| haystack.contains(word))
        })
        .collect()
}

/// A line of the list: a folder, or an entry in it.
#[derive(Debug, PartialEq, Eq)]
pub enum Row {
    /// `key` is the folder's path key; `count` is every entry inside it.
    Folder {
        key: String,
        name: String,
        depth: usize,
        count: usize,
        open: bool,
    },
    Entry {
        id: String,
        name: String,
        depth: usize,
    },
}

#[derive(Default)]
struct Folder {
    name: String,
    key: String,
    folders: HashMap<String, Folder>,
    items: Vec<(String, String)>,
    count: usize,
}

/// The rows to show: folders first, then entries, each by name the way the Finder sorts; the
/// inside of a folder only when it is in `open`, or when `open_all`.
pub fn rows<'a>(
    entries: impl IntoIterator<Item = &'a Entry>,
    open: &HashSet<String>,
    open_all: bool,
) -> Vec<Row> {
    let mut root = Folder::default();
    for entry in entries {
        let parts = parts(&entry.path);
        let Some((name, folders)) = parts.split_last() else {
            continue;
        };
        let mut folder = &mut root;
        for part in folders {
            let lowered = key(part);
            let inner = if folder.key.is_empty() {
                lowered.clone()
            } else {
                format!("{}/{lowered}", folder.key)
            };
            folder = folder.folders.entry(lowered).or_insert_with(|| Folder {
                name: (*part).to_owned(),
                key: inner,
                ..Folder::default()
            });
            folder.count += 1;
        }
        folder.items.push(((*name).to_owned(), entry.id.clone()));
    }
    let mut rows = Vec::new();
    flatten(root, 0, open, open_all, &mut rows);
    rows
}

fn flatten(
    folder: Folder,
    depth: usize,
    open: &HashSet<String>,
    open_all: bool,
    rows: &mut Vec<Row>,
) {
    let mut folders: Vec<Folder> = folder.folders.into_values().collect();
    folders.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    for sub in folders {
        let is_open = open_all || open.contains(&sub.key);
        rows.push(Row::Folder {
            key: sub.key.clone(),
            name: sub.name.clone(),
            depth,
            count: sub.count,
            open: is_open,
        });
        if is_open {
            flatten(sub, depth + 1, open, open_all, rows);
        }
    }
    let mut items = folder.items;
    items.sort_by(|a, b| natural_cmp(&a.0, &b.0));
    rows.extend(
        items
            .into_iter()
            .map(|(name, id)| Row::Entry { id, name, depth }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entries() -> Vec<Entry> {
        let mut private = Entry::note("p", "Private/Key", "", true);
        private.text = "hidden".into();
        let mut file = Entry::file("f2", "Resume/Stack 10/Jane.pdf", "2");
        file.memo = "Backend résumé".into();
        vec![
            private,
            file,
            Entry::file("f1", "resume/Stack 2/Jane.pdf", "1"),
            Entry::note("n", "About", "I like Rust", false),
        ]
    }

    #[test]
    fn every_word_must_be_found_and_private_words_are_not_searched() {
        let entries = entries();
        let ids = |query: &str| -> Vec<String> {
            matching(&entries, query)
                .iter()
                .map(|e| e.id.clone())
                .collect()
        };
        assert_eq!(ids("resume jane"), ["f2", "f1"]);
        assert_eq!(ids("RUST like"), ["n"]);
        assert!(ids("hidden").is_empty());
        assert_eq!(ids("  ").len(), 4);
    }

    #[test]
    fn folders_come_first_and_open_only_when_asked() {
        let entries = entries();
        let closed = rows(&entries, &HashSet::new(), false);
        assert_eq!(
            closed,
            [
                Row::Folder {
                    key: "private".into(),
                    name: "Private".into(),
                    depth: 0,
                    count: 1,
                    open: false
                },
                Row::Folder {
                    key: "resume".into(),
                    name: "Resume".into(),
                    depth: 0,
                    count: 2,
                    open: false
                },
                Row::Entry {
                    id: "n".into(),
                    name: "About".into(),
                    depth: 0
                },
            ]
        );
        let all = rows(&entries, &HashSet::new(), true);
        let names: Vec<(usize, String)> = all
            .iter()
            .map(|row| match row {
                Row::Folder { name, depth, .. } | Row::Entry { name, depth, .. } => {
                    (*depth, name.clone())
                }
            })
            .collect();
        assert_eq!(
            names,
            [
                (0, "Private"),
                (1, "Key"),
                (0, "Resume"),
                (1, "Stack 2"),
                (2, "Jane.pdf"),
                (1, "Stack 10"),
                (2, "Jane.pdf"),
                (0, "About")
            ]
            .map(|(depth, name)| (depth, name.to_owned()))
        );
    }
}
