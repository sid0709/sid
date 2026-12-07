//! Bookmarks with folders inside folders, as browser-core keeps them and desktop's Bookmarks
//! page edits them. A folder is named by its path (the index of a top-level folder among the
//! bookmarks, then the index of each folder inside the one before); a page by its folder's path
//! and its index there, where an empty path is the top.

use browser_core::{
    Bookmark, Link, NEW_TAB,
    bookmark_tree::{self, PagePlace},
    bookmarks_html, web_address,
};

use super::{MobileLibrary, bookmark_import, matches_words, words_of};

/// The biggest bookmarks file read: the page that was exported with its icons is a few megabytes.
const LARGEST_FILE: usize = 32 * 1024 * 1024;

/// Where a bookmarked page is.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobilePlace {
    /// The path of the folder the page is in; empty for a page at the top.
    pub folder: Vec<u32>,
    /// Its index among the pages of that folder (among all bookmarks, at the top).
    pub index: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileBookmark {
    pub title: String,
    pub address: String,
    /// The folder the page is in, named in full as "Work › Notes"; `None` for a page at the top.
    pub folder: Option<String>,
    pub place: MobilePlace,
}

/// One line of a folder's list: a folder, or a page.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileBookmarkEntry {
    pub is_folder: bool,
    pub title: String,
    /// The page's address; empty for a folder.
    pub address: String,
    /// A folder's own path; for a page, the path of the folder it is in.
    pub path: Vec<u32>,
    /// A page's index in its folder (`MobilePlace::index`); a folder's among its siblings.
    pub index: u32,
    /// For a folder, the pages in it, those in folders inside it too.
    pub page_count: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileFolder {
    pub path: Vec<u32>,
    /// The folder named in full, as "Work › Notes".
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileImport {
    /// Pages in the file. None means it was no bookmarks file.
    pub found: u32,
    /// Pages that were new and are now in a folder named after the file's source.
    pub added: u32,
}

/// Folders and pages of one folder's list, each with its index there.
type Folders<'a> = Vec<(usize, &'a Bookmark)>;
type Pages<'a> = Vec<(usize, &'a Link)>;

fn path_of(path: &[u32]) -> Vec<usize> {
    path.iter()
        .map(|index| usize::try_from(*index).unwrap_or(usize::MAX))
        .collect()
}

fn mobile_path(path: &[usize]) -> Vec<u32> {
    path.iter()
        .map(|index| u32::try_from(*index).unwrap_or(u32::MAX))
        .collect()
}

fn place_of(place: &MobilePlace) -> PagePlace {
    let index = usize::try_from(place.index).unwrap_or(usize::MAX);
    if place.folder.is_empty() {
        PagePlace::Top(index)
    } else {
        PagePlace::In(path_of(&place.folder), index)
    }
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// A page's address as a bookmark keeps it, or none when it is no web page.
fn bookmark_address(address: &str) -> Option<String> {
    web_address(address).filter(|address| address != NEW_TAB)
}

/// Every page with its place and its folder's full name, in the order of the Bookmarks page.
fn walk(bookmarks: &[Bookmark]) -> Vec<MobileBookmark> {
    let mut pages = Vec::new();
    for (index, entry) in bookmarks.iter().enumerate() {
        if let Bookmark::Page(page) = entry {
            pages.push(MobileBookmark {
                title: page.title.clone(),
                address: page.url.clone(),
                folder: None,
                place: MobilePlace {
                    folder: Vec::new(),
                    index: count(index),
                },
            });
        }
    }
    for (path, name) in bookmark_tree::folder_paths(bookmarks) {
        let Some(Bookmark::Folder { pages: inside, .. }) = bookmark_tree::folder(bookmarks, &path)
        else {
            continue;
        };
        for (index, page) in inside.iter().enumerate() {
            pages.push(MobileBookmark {
                title: page.title.clone(),
                address: page.url.clone(),
                folder: Some(name.clone()),
                place: MobilePlace {
                    folder: mobile_path(&path),
                    index: count(index),
                },
            });
        }
    }
    pages
}

/// Whether a page is bookmarked anywhere, in folders inside folders too (browser-core's own
/// check looks one folder deep).
fn bookmarked(bookmarks: &[Bookmark], address: &str) -> bool {
    bookmarks
        .iter()
        .flat_map(bookmark_tree::all_pages)
        .any(|page| page.url == address)
}

/// Removes every bookmark of the address, from any folder. Returns whether there was one.
fn forget(bookmarks: &mut Vec<Bookmark>, address: &str) -> bool {
    let mut removed = false;
    bookmarks.retain_mut(|entry| match entry {
        Bookmark::Page(page) => {
            let keep = page.url != address;
            removed |= !keep;
            keep
        }
        Bookmark::Folder { pages, folders, .. } => {
            let before = pages.len();
            pages.retain(|page| page.url != address);
            removed |= pages.len() != before;
            removed |= forget(folders, address);
            true
        }
    });
    removed
}

fn remove_page(bookmarks: &mut Vec<Bookmark>, place: &PagePlace) -> bool {
    match place {
        PagePlace::Top(index) => {
            if matches!(bookmarks.get(*index), Some(Bookmark::Page(_))) {
                bookmarks.remove(*index);
                true
            } else {
                false
            }
        }
        PagePlace::In(path, index) => match bookmark_tree::folder_mut(bookmarks, path) {
            Some(Bookmark::Folder { pages, .. }) if *index < pages.len() => {
                pages.remove(*index);
                true
            }
            _ => false,
        },
    }
}

#[uniffi::export]
impl MobileLibrary {
    /// Every bookmarked page, those at the top first, then the folders' in order.
    pub fn bookmarks(&self) -> Vec<MobileBookmark> {
        walk(&self.state().profile.bookmarks)
    }

    /// The pages whose title, address or folder has every word of `query`.
    pub fn search_bookmarks(&self, query: String) -> Vec<MobileBookmark> {
        let words = words_of(&query);
        walk(&self.state().profile.bookmarks)
            .into_iter()
            .filter(|page| {
                let place = format!(
                    "{} {}",
                    page.title,
                    page.folder.as_deref().unwrap_or_default()
                );
                matches_words(&words, &place, &page.address)
            })
            .collect()
    }

    /// What a folder lists, its folders first and then its pages. An empty path is the top;
    /// a path that names no folder lists nothing.
    pub fn bookmark_entries(&self, folder: Vec<u32>) -> Vec<MobileBookmarkEntry> {
        let state = self.state();
        let bookmarks = &state.profile.bookmarks;
        let path = path_of(&folder);
        let (folders, pages): (Folders, Pages) = if path.is_empty() {
            (
                bookmarks
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| matches!(entry, Bookmark::Folder { .. }))
                    .collect(),
                bookmarks
                    .iter()
                    .enumerate()
                    .filter_map(|(index, entry)| match entry {
                        Bookmark::Page(page) => Some((index, page)),
                        Bookmark::Folder { .. } => None,
                    })
                    .collect(),
            )
        } else {
            let Some(Bookmark::Folder { pages, folders, .. }) =
                bookmark_tree::folder(bookmarks, &path)
            else {
                return Vec::new();
            };
            (
                folders.iter().enumerate().collect(),
                pages.iter().enumerate().collect(),
            )
        };
        let mut entries = Vec::new();
        for (index, entry) in folders {
            let Bookmark::Folder { title, .. } = entry else {
                continue;
            };
            let mut own = path.clone();
            own.push(index);
            entries.push(MobileBookmarkEntry {
                is_folder: true,
                title: title.clone(),
                address: String::new(),
                path: mobile_path(&own),
                index: count(index),
                page_count: count(bookmark_tree::all_pages(entry).len()),
            });
        }
        for (index, page) in pages {
            entries.push(MobileBookmarkEntry {
                is_folder: false,
                title: page.title.clone(),
                address: page.url.clone(),
                path: folder.clone(),
                index: count(index),
                page_count: 0,
            });
        }
        entries
    }

    /// A folder's own name, or none for the top and for a path that names no folder.
    pub fn bookmark_folder_name(&self, folder: Vec<u32>) -> Option<String> {
        match bookmark_tree::folder(&self.state().profile.bookmarks, &path_of(&folder))? {
            Bookmark::Folder { title, .. } => Some(title.clone()),
            Bookmark::Page(_) => None,
        }
    }

    /// Every folder with its path and full name, for choosing where to put a page.
    pub fn bookmark_folders(&self) -> Vec<MobileFolder> {
        bookmark_tree::folder_paths(&self.state().profile.bookmarks)
            .into_iter()
            .map(|(path, name)| MobileFolder {
                path: mobile_path(&path),
                name,
            })
            .collect()
    }

    pub fn is_bookmarked(&self, address: String) -> bool {
        bookmarked(&self.state().profile.bookmarks, &address)
    }

    /// Where the page is bookmarked, if it is.
    pub fn find_bookmark(&self, address: String) -> Option<MobileBookmark> {
        walk(&self.state().profile.bookmarks)
            .into_iter()
            .find(|page| page.address == address)
    }

    /// Saves the page at the top, or removes it when it is already bookmarked. Returns whether
    /// anything changed.
    pub fn toggle_bookmark(&self, title: String, address: String) -> bool {
        self.edit(|profile| {
            let Some(address) = bookmark_address(&address) else {
                return (false, false);
            };
            if !forget(&mut profile.bookmarks, &address) {
                profile
                    .bookmarks
                    .push(Bookmark::Page(Link::new(title, address)));
            }
            (true, true)
        })
    }

    /// Saves the page in a folder (the top for an empty path). False when it is no web page, is
    /// bookmarked already, or the folder is not there.
    pub fn add_bookmark(&self, title: String, address: String, folder: Vec<u32>) -> bool {
        self.edit(|profile| {
            let Some(address) = bookmark_address(&address) else {
                return (false, false);
            };
            if bookmarked(&profile.bookmarks, &address) {
                return (false, false);
            }
            let page = Link::new(title, address);
            let added = if folder.is_empty() {
                profile.bookmarks.push(Bookmark::Page(page));
                true
            } else {
                match bookmark_tree::folder_mut(&mut profile.bookmarks, &path_of(&folder)) {
                    Some(Bookmark::Folder { pages, .. }) => {
                        pages.push(page);
                        true
                    }
                    _ => false,
                }
            };
            (added, added)
        })
    }

    /// Gives a bookmarked page a new title and address.
    pub fn edit_bookmark(&self, place: MobilePlace, title: String, address: String) -> bool {
        self.edit(|profile| {
            let Some(address) = bookmark_address(&address) else {
                return (false, false);
            };
            let changed = bookmark_tree::edit_page(
                &mut profile.bookmarks,
                &place_of(&place),
                &title,
                &address,
            );
            (changed, changed)
        })
    }

    /// Moves a bookmarked page into a folder, or to the top for an empty path.
    pub fn move_bookmark(&self, place: MobilePlace, folder: Vec<u32>) -> bool {
        self.edit(|profile| {
            let changed = bookmark_tree::move_page(
                &mut profile.bookmarks,
                &place_of(&place),
                &path_of(&folder),
            );
            (changed, changed)
        })
    }

    pub fn remove_bookmark(&self, place: MobilePlace) -> bool {
        self.edit(|profile| {
            let changed = remove_page(&mut profile.bookmarks, &place_of(&place));
            (changed, changed)
        })
    }

    /// Makes a folder inside the folder at `parent`, or at the top for an empty path.
    pub fn add_bookmark_folder(&self, parent: Vec<u32>, title: String) -> bool {
        self.edit(|profile| {
            let changed =
                bookmark_tree::add_folder(&mut profile.bookmarks, &path_of(&parent), &title);
            (changed, changed)
        })
    }

    pub fn rename_bookmark_folder(&self, folder: Vec<u32>, title: String) -> bool {
        self.edit(|profile| {
            let changed =
                bookmark_tree::rename_folder(&mut profile.bookmarks, &path_of(&folder), &title);
            (changed, changed)
        })
    }

    /// Removes a folder with what it holds.
    pub fn remove_bookmark_folder(&self, folder: Vec<u32>) -> bool {
        self.edit(|profile| {
            let changed = bookmark_tree::remove_folder(&mut profile.bookmarks, &path_of(&folder));
            (changed, changed)
        })
    }

    /// The bookmarks as the HTML file every browser imports.
    pub fn export_bookmarks_html(&self) -> String {
        bookmarks_html(&self.state().profile.bookmarks)
    }

    /// Adds the pages of a bookmarks HTML file that are not saved yet, in a folder named
    /// `source`, with the folders they were in.
    pub fn import_bookmarks_html(&self, html: String, source: String) -> MobileImport {
        if html.len() > LARGEST_FILE {
            return MobileImport { found: 0, added: 0 };
        }
        let parsed = bookmark_import::parse(&html);
        let source = match source.trim() {
            "" => "Imported".to_owned(),
            name => name.chars().take(100).collect(),
        };
        let added = self.edit(|profile| {
            let (added, _) = profile.import_browser_data(source, parsed.bookmarks, Vec::new());
            (added, added > 0)
        });
        MobileImport {
            found: count(parsed.pages),
            added: count(added),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn library_in(folder: &Path) -> MobileLibrary {
        MobileLibrary::new(folder.join("library.json").to_string_lossy().into_owned())
    }

    fn place(folder: &[u32], index: u32) -> MobilePlace {
        MobilePlace {
            folder: folder.to_vec(),
            index,
        }
    }

    fn names(entries: &[MobileBookmarkEntry]) -> Vec<String> {
        entries
            .iter()
            .map(|entry| {
                if entry.is_folder {
                    format!("[{}] {}", entry.page_count, entry.title)
                } else {
                    entry.title.clone()
                }
            })
            .collect()
    }

    #[test]
    fn folders_are_made_listed_renamed_and_removed_with_their_pages() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        assert!(library.add_bookmark_folder(vec![], "Work".into()));
        assert!(library.add_bookmark_folder(vec![0], "Notes".into()));
        assert!(!library.add_bookmark_folder(vec![7], "Nowhere".into()));
        assert!(!library.add_bookmark_folder(vec![], "  ".into()));
        assert!(library.add_bookmark("Plan".into(), "https://plan.example/".into(), vec![0]));
        assert!(library.add_bookmark("Deep".into(), "https://deep.example/".into(), vec![0, 0]));
        assert!(library.add_bookmark("Top".into(), "https://top.example/".into(), vec![]));
        assert!(
            !library.add_bookmark("Again".into(), "https://top.example/".into(), vec![]),
            "saved already"
        );
        assert!(!library.add_bookmark("Blank".into(), "about:blank".into(), vec![]));
        assert!(!library.add_bookmark("Lost".into(), "https://lost.example/".into(), vec![9]));

        assert_eq!(
            names(&library.bookmark_entries(vec![])),
            ["[2] Work", "Top"]
        );
        assert_eq!(
            names(&library.bookmark_entries(vec![0])),
            ["[1] Notes", "Plan"]
        );
        assert_eq!(names(&library.bookmark_entries(vec![0, 0])), ["Deep"]);
        assert!(library.bookmark_entries(vec![5]).is_empty());
        let entries = library.bookmark_entries(vec![0]);
        assert_eq!(
            entries[0].path,
            [0, 0],
            "a folder entry carries its own path"
        );
        assert_eq!(
            entries[1].path,
            [0],
            "a page entry carries the folder it is in"
        );
        assert_eq!(
            library.bookmark_folder_name(vec![0, 0]).as_deref(),
            Some("Notes")
        );
        assert_eq!(library.bookmark_folder_name(vec![]), None);
        let folders: Vec<_> = library
            .bookmark_folders()
            .into_iter()
            .map(|folder| folder.name)
            .collect();
        assert_eq!(folders, ["Work", "Work › Notes"]);

        assert!(library.rename_bookmark_folder(vec![0, 0], "Ideas".into()));
        assert_eq!(
            library.bookmark_folder_name(vec![0, 0]).as_deref(),
            Some("Ideas")
        );
        let reopened = library_in(folder.path());
        assert_eq!(
            names(&reopened.bookmark_entries(vec![0])),
            ["[1] Ideas", "Plan"]
        );

        assert!(reopened.remove_bookmark_folder(vec![0]));
        assert!(!reopened.is_bookmarked("https://deep.example/".into()));
        assert!(!reopened.remove_bookmark_folder(vec![]));
        assert_eq!(names(&reopened.bookmark_entries(vec![])), ["Top"]);
    }

    #[test]
    fn a_page_is_found_edited_moved_and_removed_by_its_place() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        library.add_bookmark_folder(vec![], "Work".into());
        library.add_bookmark("One".into(), "https://one.example/".into(), vec![]);
        library.add_bookmark("Two".into(), "https://two.example/".into(), vec![0]);
        let found = library
            .find_bookmark("https://two.example/".into())
            .unwrap();
        assert_eq!(found.folder.as_deref(), Some("Work"));
        assert_eq!(found.place, place(&[0], 0));
        let top = library
            .find_bookmark("https://one.example/".into())
            .unwrap();
        assert_eq!(
            top.place,
            place(&[], 1),
            "the folder is the first bookmark, the page the second"
        );

        assert!(library.edit_bookmark(
            top.place.clone(),
            "First".into(),
            "https://first.example/x".into()
        ));
        assert!(!library.edit_bookmark(top.place.clone(), "Bad".into(), "javascript:1".into()));
        assert!(!library.edit_bookmark(
            place(&[], 0),
            "A folder".into(),
            "https://f.example/".into()
        ));
        assert!(library.is_bookmarked("https://first.example/x".into()));
        assert!(!library.is_bookmarked("https://one.example/".into()));

        assert!(library.move_bookmark(place(&[], 1), vec![0]));
        assert_eq!(names(&library.bookmark_entries(vec![0])), ["Two", "First"]);
        assert!(library.move_bookmark(place(&[0], 0), vec![]));
        assert_eq!(
            names(&library.bookmark_entries(vec![])),
            ["[1] Work", "Two"]
        );
        assert!(!library.move_bookmark(place(&[0], 9), vec![]));

        assert!(library.remove_bookmark(place(&[], 1)));
        assert!(!library.remove_bookmark(place(&[], 1)));
        assert!(
            !library.remove_bookmark(place(&[], 0)),
            "a folder is not a page"
        );
        assert!(library.remove_bookmark(place(&[0], 0)));
        assert!(library.bookmarks().is_empty());
    }

    #[test]
    fn the_flat_list_names_the_folder_in_full_and_is_searched_by_words() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        library.add_bookmark_folder(vec![], "Work".into());
        library.add_bookmark_folder(vec![0], "Notes".into());
        library.add_bookmark(
            "Deep notes".into(),
            "https://deep.example/".into(),
            vec![0, 0],
        );
        library.add_bookmark("Mail".into(), "https://mail.example/".into(), vec![]);
        let listed: Vec<_> = library
            .bookmarks()
            .into_iter()
            .map(|page| (page.address, page.folder))
            .collect();
        assert_eq!(
            listed,
            [
                ("https://mail.example/".to_owned(), None),
                (
                    "https://deep.example/".to_owned(),
                    Some("Work › Notes".to_owned())
                ),
            ]
        );
        assert_eq!(
            library.search_bookmarks("work".into()).len(),
            1,
            "the folder's name counts"
        );
        assert_eq!(library.search_bookmarks("DEEP notes".into()).len(), 1);
        assert_eq!(
            library.search_bookmarks("mail.example".into())[0].title,
            "Mail"
        );
        assert!(library.search_bookmarks("nothing".into()).is_empty());
        assert_eq!(library.search_bookmarks(String::new()).len(), 2);
    }

    #[test]
    fn the_star_toggles_a_page_at_the_top() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        assert!(library.toggle_bookmark("Example".into(), "https://example.org".into()));
        assert!(library.is_bookmarked("https://example.org/".into()));
        assert!(!library.toggle_bookmark("Start".into(), "about:blank".into()));
        assert!(!library.toggle_bookmark("Script".into(), "javascript:1".into()));
        assert!(library.toggle_bookmark("Example".into(), "https://example.org".into()));
        assert!(library.bookmarks().is_empty());
    }

    #[test]
    fn an_export_comes_back_through_an_import_into_a_folder_of_its_own() {
        let from = tempfile::tempdir().unwrap();
        let source = library_in(from.path());
        source.add_bookmark_folder(vec![], "Work".into());
        source.add_bookmark_folder(vec![0], "Notes".into());
        source.add_bookmark(
            "A & B".into(),
            "https://a.example/?x=1&y=2".into(),
            vec![0, 0],
        );
        source.add_bookmark("Top".into(), "https://top.example/".into(), vec![]);
        let html = source.export_bookmarks_html();
        assert!(html.starts_with("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));

        let to = tempfile::tempdir().unwrap();
        let target = library_in(to.path());
        target.add_bookmark("Top".into(), "https://top.example/".into(), vec![]);
        let result = target.import_bookmarks_html(html.clone(), "Imported from a file".into());
        assert_eq!(
            (result.found, result.added),
            (2, 1),
            "a saved page is not added again"
        );
        let folders: Vec<_> = target
            .bookmark_folders()
            .into_iter()
            .map(|folder| folder.name)
            .collect();
        assert_eq!(
            folders,
            [
                "Imported from a file",
                "Imported from a file › Work",
                "Imported from a file › Work › Notes"
            ]
        );
        let page = target
            .find_bookmark("https://a.example/?x=1&y=2".into())
            .unwrap();
        assert_eq!(page.title, "A & B");
        // The import was saved.
        assert!(library_in(to.path()).is_bookmarked("https://a.example/?x=1&y=2".into()));
        // The same file again adds nothing.
        assert_eq!(target.import_bookmarks_html(html, String::new()).added, 0);
    }

    #[test]
    fn a_file_that_is_no_bookmarks_file_changes_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        let result =
            library.import_bookmarks_html("<html><body>Hi</body></html>".into(), "x".into());
        assert_eq!((result.found, result.added), (0, 0));
        assert!(library.bookmarks().is_empty());
        let big = " ".repeat(LARGEST_FILE + 1);
        assert_eq!(library.import_bookmarks_html(big, "x".into()).found, 0);
        // Pages that cannot be kept are found but not added.
        let result = library.import_bookmarks_html(
            "<DL><DT><A HREF=\"javascript:1\">Script</A><DT><A HREF=\"https://ok.example/\">Ok</A></DL>".into(),
            "Odd".into(),
        );
        assert_eq!((result.found, result.added), (2, 1));
    }
}
