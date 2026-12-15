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
    /// Another browser's data, brought when sync turns on: into a profile with no bookmarks
    /// yet, its bookmarks stand where they stood there (the bar's at the top) instead of in a
    /// folder named after it. Returns the bookmarks and history entries added.
    pub fn bring_browser_data(
        &mut self,
        source: String,
        bookmarks: Vec<Bookmark>,
        history: Vec<Link>,
    ) -> (usize, usize) {
        let empty = self.bookmarks.is_empty();
        let counts = self.import_browser_data(source, bookmarks, history);
        if empty
            && counts.0 > 0
            && let Some(Bookmark::Folder { pages, folders, .. }) = self.bookmarks.pop()
        {
            self.bookmarks.extend(pages.into_iter().map(Bookmark::Page));
            self.bookmarks.extend(folders);
        }
        counts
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
                let title = title.trim().chars().take(400).collect::<String>();
                if !inside.is_empty() || !deeper.is_empty() {
                    folders.push(Bookmark::Folder {
                        title: if title.is_empty() {
                            "Folder".into()
                        } else {
                            title
                        },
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
        assert_eq!(fresh.bring_browser_data("Chrome".into(), chrome(), history), (2, 1));
        let paths: Vec<_> = crate::bookmark_tree::folder_paths(&fresh.bookmarks)
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        assert_eq!(paths, ["Other Bookmarks"]);
        assert!(matches!(&fresh.bookmarks[0], Bookmark::Page(page) if page.url == "https://mail.example/"));

        let mut used = Profile {
            bookmarks: vec![Bookmark::Page(Link::new("Known", "https://known.example/"))],
            ..Profile::default()
        };
        assert_eq!(used.bring_browser_data("Chrome".into(), chrome(), Vec::new()).0, 2);
        assert!(matches!(&used.bookmarks[1], Bookmark::Folder { title, .. } if title == "Chrome"));
        // Brought again, nothing is added twice.
        assert_eq!(used.bring_browser_data("Chrome".into(), chrome(), Vec::new()).0, 0);
    }
}
