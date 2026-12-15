use std::collections::HashSet;

use super::{Bookmark, Link, Profile};
use crate::{NEW_TAB, web_address};

impl Profile {
    /// Merge the supported data into this profile without changing existing entries.
    pub fn import_browser_data(
        &mut self,
        source: String,
        bookmarks: Vec<Bookmark>,
        history: Vec<Link>,
    ) -> (usize, usize) {
        let mut known_bookmarks = self
            .bookmarks
            .iter()
            .flat_map(super::bookmark_tree::all_pages)
            .map(|page| page.url)
            .collect();
        // The other browser's folders stay folders, inside one named after it.
        let (pages, folders) = unique_tree(bookmarks, &mut known_bookmarks, 1);
        let imported = Bookmark::Folder {
            title: source,
            pages,
            folders,
        };
        let added_bookmarks = super::bookmark_tree::all_pages(&imported).len();
        if added_bookmarks > 0 {
            self.bookmarks.push(imported);
        }

        let capacity = super::HISTORY_LIMIT.saturating_sub(self.history.len());
        let mut known_history = self.history.iter().map(|page| page.url.clone()).collect();
        let before = self.history.len();
        self.history
            .extend(unique(history, &mut known_history).take(capacity));
        (added_bookmarks, self.history.len() - before)
    }
}

impl Profile {
    /// Another browser's data, brought when sync turns on and again at each "Sync now", since the
    /// person may keep using that browser. Returns the bookmarks and history entries added.
    ///
    /// Its bookmarks stand where they stand there: at the top of a profile that had none yet, or
    /// that was filled from it before; else, the first time, in a folder named after it. Brought
    /// again, a page new there goes into the folder of the same name and place here, so that a
    /// bookmark added in the other browser shows up where it was added there. What this profile
    /// already has stays as it is.
    pub fn bring_browser_data(
        &mut self,
        source: String,
        bookmarks: Vec<Bookmark>,
        history: Vec<Link>,
    ) -> (usize, usize) {
        let mut seen: HashSet<String> = self
            .bookmarks
            .iter()
            .flat_map(super::bookmark_tree::all_pages)
            .map(|page| page.url)
            .collect();
        let filled_from_it = bookmarks
            .iter()
            .flat_map(super::bookmark_tree::all_pages)
            .filter_map(|page| web_address(&page.url))
            .any(|url| seen.contains(&url));
        let own_folder = self
            .bookmarks
            .iter()
            .position(|entry| matches!(entry, Bookmark::Folder { title, .. } if *title == source));
        let added = match own_folder {
            Some(index) => match &mut self.bookmarks[index] {
                Bookmark::Folder { pages, folders, .. } => {
                    merge_into_folder(pages, folders, bookmarks, &mut seen, 2)
                }
                Bookmark::Page(_) => 0,
            },
            None if self.bookmarks.is_empty() || filled_from_it => {
                merge_into_top(&mut self.bookmarks, bookmarks, &mut seen)
            }
            None => {
                let (pages, folders) = unique_tree(bookmarks, &mut seen, 1);
                let imported = Bookmark::Folder {
                    title: source,
                    pages,
                    folders,
                };
                let added = super::bookmark_tree::all_pages(&imported).len();
                if added > 0 {
                    self.bookmarks.push(imported);
                }
                added
            }
        };

        let capacity = super::HISTORY_LIMIT.saturating_sub(self.history.len());
        let mut known_history = self.history.iter().map(|page| page.url.clone()).collect();
        let before = self.history.len();
        self.history
            .extend(unique(history, &mut known_history).take(capacity));
        (added, self.history.len() - before)
    }
}

/// Adds the new pages of `entries` to the top of a profile's bookmarks, each into the folder of
/// the same name it stands in there; returns how many were added.
fn merge_into_top(
    top: &mut Vec<Bookmark>,
    entries: Vec<Bookmark>,
    seen: &mut HashSet<String>,
) -> usize {
    let mut added = 0;
    for entry in entries {
        match entry {
            Bookmark::Page(page) => {
                for page in unique(vec![page], seen) {
                    top.push(Bookmark::Page(page));
                    added += 1;
                }
            }
            Bookmark::Folder {
                title,
                pages,
                folders,
            } => {
                let title = folder_title(&title);
                let inside = children(pages, folders);
                added += merge_folder(top, title, inside, seen, 2);
            }
        }
    }
    added
}

/// Adds the new pages of `entries` to a folder, each into the folder of the same name it stands
/// in there; returns how many were added.
fn merge_into_folder(
    pages: &mut Vec<Link>,
    folders: &mut Vec<Bookmark>,
    entries: Vec<Bookmark>,
    seen: &mut HashSet<String>,
    depth: usize,
) -> usize {
    let mut added = 0;
    for entry in entries {
        match entry {
            Bookmark::Page(page) => {
                let before = pages.len();
                pages.extend(unique(vec![page], seen));
                added += pages.len() - before;
            }
            folder @ Bookmark::Folder { .. } if depth >= DEEPEST => {
                let before = pages.len();
                pages.extend(unique(super::bookmark_tree::all_pages(&folder), seen));
                added += pages.len() - before;
            }
            Bookmark::Folder {
                title,
                pages: inside,
                folders: deeper,
            } => {
                let title = folder_title(&title);
                added += merge_folder(folders, title, children(inside, deeper), seen, depth + 1);
            }
        }
    }
    added
}

/// Adds `entries` to the folder named `title` among `siblings`, made when there is none and
/// something new goes in it.
fn merge_folder(
    siblings: &mut Vec<Bookmark>,
    title: String,
    entries: Vec<Bookmark>,
    seen: &mut HashSet<String>,
    depth: usize,
) -> usize {
    let existing = siblings.iter_mut().find_map(|entry| match entry {
        Bookmark::Folder {
            title: name,
            pages,
            folders,
        } if *name == title => Some((pages, folders)),
        _ => None,
    });
    if let Some((pages, folders)) = existing {
        return merge_into_folder(pages, folders, entries, seen, depth);
    }
    let (pages, folders) = unique_tree(entries, seen, depth);
    let folder = Bookmark::Folder {
        title,
        pages,
        folders,
    };
    let added = super::bookmark_tree::all_pages(&folder).len();
    if added > 0 {
        siblings.push(folder);
    }
    added
}

fn children(pages: Vec<Link>, folders: Vec<Bookmark>) -> Vec<Bookmark> {
    let mut entries: Vec<Bookmark> = pages.into_iter().map(Bookmark::Page).collect();
    entries.extend(folders);
    entries
}

/// A folder's name as it is kept: trimmed, at most 400 characters, never empty.
fn folder_title(title: &str) -> String {
    let title = title.trim().chars().take(400).collect::<String>();
    if title.is_empty() {
        "Folder".into()
    } else {
        title
    }
}

/// Folders deeper than this are folded into the one above.
const DEEPEST: usize = 11;

/// The pages and folders of `entries` that are new, folders that end up empty left out.
fn unique_tree(
    entries: Vec<Bookmark>,
    seen: &mut HashSet<String>,
    depth: usize,
) -> (Vec<Link>, Vec<Bookmark>) {
    let mut pages = Vec::new();
    let mut folders = Vec::new();
    for entry in entries {
        match entry {
            Bookmark::Page(page) => pages.extend(unique(vec![page], seen)),
            folder @ Bookmark::Folder { .. } if depth >= DEEPEST => {
                pages.extend(unique(super::bookmark_tree::all_pages(&folder), seen));
            }
            Bookmark::Folder {
                title,
                pages: inside,
                folders: deeper,
            } => {
                let mut entries: Vec<Bookmark> = inside.into_iter().map(Bookmark::Page).collect();
                entries.extend(deeper);
                let (inside, deeper) = unique_tree(entries, seen, depth + 1);
                if !inside.is_empty() || !deeper.is_empty() {
                    folders.push(Bookmark::Folder {
                        title: folder_title(&title),
                        pages: inside,
                        folders: deeper,
                    });
                }
            }
        }
    }
    (pages, folders)
}

fn unique(links: Vec<Link>, seen: &mut HashSet<String>) -> impl Iterator<Item = Link> + '_ {
    links.into_iter().filter_map(move |mut link| {
        let url = web_address(&link.url).filter(|address| address != NEW_TAB)?;
        if !seen.insert(url.clone()) {
            return None;
        }
        link.url = url;
        Some(link)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_import_keeps_its_folders_and_skips_what_is_saved() {
        let mut profile = Profile {
            bookmarks: vec![Bookmark::Page(Link::new("Known", "https://known.example/"))],
            ..Profile::default()
        };
        let imported = vec![
            Bookmark::Page(Link::new("Known", "https://known.example/")),
            Bookmark::Folder {
                title: "Work".into(),
                pages: vec![Link::new("Mail", "https://mail.example/")],
                folders: vec![
                    Bookmark::Folder {
                        title: "Old".into(),
                        pages: vec![Link::new("Known", "https://known.example/")],
                        folders: Vec::new(),
                    },
                    Bookmark::Folder {
                        title: "Projects".into(),
                        pages: vec![Link::new("Board", "https://board.example/")],
                        folders: Vec::new(),
                    },
                ],
            },
        ];
        let (added, _) = profile.import_browser_data("Chrome".into(), imported, Vec::new());
        assert_eq!(added, 2);
        let paths: Vec<_> = crate::bookmark_tree::folder_paths(&profile.bookmarks)
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        assert_eq!(
            paths,
            ["Chrome", "Chrome › Work", "Chrome › Work › Projects"]
        );
    }

    #[test]
    fn brought_bookmarks_stand_at_the_top_of_an_empty_profile_only() {
        let chrome = || {
            vec![
                Bookmark::Page(Link::new("Mail", "https://mail.example/")),
                Bookmark::Folder {
                    title: "Other Bookmarks".into(),
                    pages: vec![Link::new("Board", "https://board.example/")],
                    folders: Vec::new(),
                },
            ]
        };
        let mut fresh = Profile::default();
        let history = vec![Link::new("Mail", "https://mail.example/")];
        assert_eq!(
            fresh.bring_browser_data("Chrome".into(), chrome(), history),
            (2, 1)
        );
        let paths: Vec<_> = crate::bookmark_tree::folder_paths(&fresh.bookmarks)
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        assert_eq!(paths, ["Other Bookmarks"]);
        assert!(
            matches!(&fresh.bookmarks[0], Bookmark::Page(page) if page.url == "https://mail.example/")
        );

        let mut used = Profile {
            bookmarks: vec![Bookmark::Page(Link::new("Known", "https://known.example/"))],
            ..Profile::default()
        };
        assert_eq!(
            used.bring_browser_data("Chrome".into(), chrome(), Vec::new())
                .0,
            2
        );
        assert!(matches!(&used.bookmarks[1], Bookmark::Folder { title, .. } if title == "Chrome"));
        // Brought again, nothing is added twice.
        assert_eq!(
            used.bring_browser_data("Chrome".into(), chrome(), Vec::new())
                .0,
            0
        );
    }

    #[test]
    fn a_bookmark_added_in_the_other_browser_comes_where_it_was_added() {
        let chrome = |extra: Option<Link>| {
            let mut board = vec![Link::new("Board", "https://board.example/")];
            board.extend(extra);
            vec![
                Bookmark::Page(Link::new("Mail", "https://mail.example/")),
                Bookmark::Folder {
                    title: "Work".into(),
                    pages: board,
                    folders: Vec::new(),
                },
            ]
        };
        let paths = |profile: &Profile| -> Vec<String> {
            crate::bookmark_tree::folder_paths(&profile.bookmarks)
                .into_iter()
                .map(|(_, name)| name)
                .collect()
        };
        let pages_in = |profile: &Profile, folder: &str| -> Vec<String> {
            fn find<'a>(entries: &'a [Bookmark], name: &str) -> Option<&'a Bookmark> {
                entries.iter().find_map(|entry| match entry {
                    Bookmark::Folder { title, folders, .. } => {
                        if title == name {
                            Some(entry)
                        } else {
                            find(folders, name)
                        }
                    }
                    Bookmark::Page(_) => None,
                })
            }
            match find(&profile.bookmarks, folder) {
                Some(Bookmark::Folder { pages, .. }) => {
                    pages.iter().map(|page| page.url.clone()).collect()
                }
                _ => Vec::new(),
            }
        };
        let later = || Some(Link::new("Docs", "https://docs.example/"));

        // Filled from Chrome, then a page of its own: the new Chrome page joins Chrome's folder.
        let mut fresh = Profile::default();
        assert_eq!(
            fresh
                .bring_browser_data("Chrome".into(), chrome(None), Vec::new())
                .0,
            2
        );
        fresh
            .bookmarks
            .push(Bookmark::Page(Link::new("Mine", "https://mine.example/")));
        assert_eq!(
            fresh
                .bring_browser_data("Chrome".into(), chrome(later()), Vec::new())
                .0,
            1
        );
        assert_eq!(paths(&fresh), ["Work"]);
        assert_eq!(
            pages_in(&fresh, "Work"),
            ["https://board.example/", "https://docs.example/"]
        );

        // A profile with bookmarks of its own keeps Chrome's in one folder, brought again too.
        let mut used = Profile {
            bookmarks: vec![Bookmark::Page(Link::new("Known", "https://known.example/"))],
            ..Profile::default()
        };
        assert_eq!(
            used.bring_browser_data("Chrome".into(), chrome(None), Vec::new())
                .0,
            2
        );
        assert_eq!(
            used.bring_browser_data("Chrome".into(), chrome(later()), Vec::new())
                .0,
            1
        );
        assert_eq!(paths(&used), ["Chrome", "Chrome › Work"]);
        assert_eq!(
            pages_in(&used, "Work"),
            ["https://board.example/", "https://docs.example/"]
        );
    }
}
