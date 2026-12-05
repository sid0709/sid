//! Folders inside folders. A folder is found by its path: the index of a top-level folder
//! among the bookmarks, then the index of each folder inside the one before. A page is found
//! by its folder's path and its index there, or by its index among the bookmarks at the top.

use super::{Bookmark, Link};

/// Folders deep at most, as other browsers' imports rarely go past.
const DEEPEST: usize = 12;
const LONGEST_TITLE: usize = 400;

/// Where a page is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PagePlace {
    /// Among the bookmarks at the top.
    Top(usize),
    /// In a folder, at an index.
    In(Vec<usize>, usize),
}

pub fn folder<'a>(bookmarks: &'a [Bookmark], path: &[usize]) -> Option<&'a Bookmark> {
    let (first, rest) = path.split_first()?;
    let mut current = bookmarks.get(*first)?;
    for index in rest {
        let Bookmark::Folder { folders, .. } = current else {
            return None;
        };
        current = folders.get(*index)?;
    }
    matches!(current, Bookmark::Folder { .. }).then_some(current)
}

pub fn folder_mut<'a>(bookmarks: &'a mut [Bookmark], path: &[usize]) -> Option<&'a mut Bookmark> {
    let (first, rest) = path.split_first()?;
    let mut current = bookmarks.get_mut(*first)?;
    for index in rest {
        let Bookmark::Folder { folders, .. } = current else {
            return None;
        };
        current = folders.get_mut(*index)?;
    }
    matches!(current, Bookmark::Folder { .. }).then_some(current)
}

fn checked_title(title: &str) -> Option<String> {
    let title = title.trim();
    (!title.is_empty() && title.len() <= LONGEST_TITLE).then(|| title.to_owned())
}

/// Makes a folder inside the folder at `parent`, or at the top when `parent` is empty.
pub fn add_folder(bookmarks: &mut Vec<Bookmark>, parent: &[usize], title: &str) -> bool {
    let Some(title) = checked_title(title) else {
        return false;
    };
    let made = Bookmark::Folder {
        title,
        pages: Vec::new(),
        folders: Vec::new(),
    };
    if parent.is_empty() {
        bookmarks.push(made);
        return true;
    }
    if parent.len() >= DEEPEST {
        return false;
    }
    match folder_mut(bookmarks, parent) {
        Some(Bookmark::Folder { folders, .. }) => {
            folders.push(made);
            true
        }
        _ => false,
    }
}

pub fn rename_folder(bookmarks: &mut [Bookmark], path: &[usize], title: &str) -> bool {
    let Some(new) = checked_title(title) else {
        return false;
    };
    match folder_mut(bookmarks, path) {
        Some(Bookmark::Folder { title, .. }) => {
            *title = new;
            true
        }
        _ => false,
    }
}

/// Removes the folder at `path` with what it holds.
pub fn remove_folder(bookmarks: &mut Vec<Bookmark>, path: &[usize]) -> bool {
    match path {
        [] => false,
        [index] => {
            if matches!(bookmarks.get(*index), Some(Bookmark::Folder { .. })) {
                bookmarks.remove(*index);
                true
            } else {
                false
            }
        }
        [parent @ .., index] => match folder_mut(bookmarks, parent) {
            Some(Bookmark::Folder { folders, .. }) if *index < folders.len() => {
                folders.remove(*index);
                true
            }
            _ => false,
        },
    }
}

/// Moves a page into the folder at `to`, or to the top when `to` is empty.
pub fn move_page(bookmarks: &mut Vec<Bookmark>, from: &PagePlace, to: &[usize]) -> bool {
    if !to.is_empty() && folder(bookmarks, to).is_none() {
        return false;
    }
    let page = match from {
        PagePlace::Top(index) => match bookmarks.get(*index) {
            Some(Bookmark::Page(_)) => match bookmarks.remove(*index) {
                Bookmark::Page(page) => page,
                Bookmark::Folder { .. } => return false,
            },
            _ => return false,
        },
        PagePlace::In(path, index) => {
            if path.as_slice() == to {
                return false;
            }
            match folder_mut(bookmarks, path) {
                Some(Bookmark::Folder { pages, .. }) if *index < pages.len() => {
                    pages.remove(*index)
                }
                _ => return false,
            }
        }
    };
    // Taking a page from the top shifts the folders after it.
    let to: Vec<usize> = match (from, to.split_first()) {
        (PagePlace::Top(index), Some((first, rest))) if *first > *index => {
            std::iter::once(first - 1)
                .chain(rest.iter().copied())
                .collect()
        }
        _ => to.to_vec(),
    };
    if to.is_empty() {
        bookmarks.push(Bookmark::Page(page));
        return true;
    }
    match folder_mut(bookmarks, &to) {
        Some(Bookmark::Folder { pages, .. }) => {
            pages.push(page);
            true
        }
        _ => false,
    }
}

/// Gives a page a new title and address.
pub fn edit_page(bookmarks: &mut [Bookmark], place: &PagePlace, title: &str, url: &str) -> bool {
    let page = match place {
        PagePlace::Top(index) => match bookmarks.get_mut(*index) {
            Some(Bookmark::Page(page)) => page,
            _ => return false,
        },
        PagePlace::In(path, index) => match folder_mut(bookmarks, path) {
            Some(Bookmark::Folder { pages, .. }) => match pages.get_mut(*index) {
                Some(page) => page,
                None => return false,
            },
            _ => return false,
        },
    };
    let title = title.trim();
    if title.len() > LONGEST_TITLE || url.is_empty() {
        return false;
    }
    page.title = title.to_owned();
    page.url = url.to_owned();
    true
}

/// Every folder with its path and its name in full, as "Work › Projects".
pub fn folder_paths(bookmarks: &[Bookmark]) -> Vec<(Vec<usize>, String)> {
    fn walk(
        entries: &[Bookmark],
        prefix: &[usize],
        name: &str,
        out: &mut Vec<(Vec<usize>, String)>,
    ) {
        for (index, entry) in entries.iter().enumerate() {
            let Bookmark::Folder { title, folders, .. } = entry else {
                continue;
            };
            let mut path = prefix.to_vec();
            path.push(index);
            let full = if name.is_empty() {
                title.clone()
            } else {
                format!("{name} › {title}")
            };
            out.push((path.clone(), full.clone()));
            if path.len() < DEEPEST {
                walk(folders, &path, &full, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(bookmarks, &[], "", &mut out);
    out
}

/// The pages of a folder and of the folders inside it, in order.
pub fn all_pages(bookmark: &Bookmark) -> Vec<Link> {
    match bookmark {
        Bookmark::Page(page) => vec![page.clone()],
        Bookmark::Folder { pages, folders, .. } => {
            let mut all = pages.clone();
            for folder in folders {
                all.extend(all_pages(folder));
            }
            all
        }
    }
}

/// A path as a form carries it, "0/2/1"; empty for the top.
pub fn parse_path(text: &str) -> Option<Vec<usize>> {
    if text.is_empty() {
        return Some(Vec::new());
    }
    let path: Option<Vec<usize>> = text.split('/').map(|part| part.parse().ok()).collect();
    path.filter(|path| path.len() <= DEEPEST)
}

pub fn path_text(path: &[usize]) -> String {
    path.iter()
        .map(usize::to_string)
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<Bookmark> {
        vec![
            Bookmark::Page(Link::new("Top", "https://top.example/")),
            Bookmark::Folder {
                title: "Work".into(),
                pages: vec![Link::new("Mail", "https://mail.example/")],
                folders: vec![Bookmark::Folder {
                    title: "Projects".into(),
                    pages: vec![Link::new("Board", "https://board.example/")],
                    folders: Vec::new(),
                }],
            },
        ]
    }

    #[test]
    fn folders_are_found_by_their_path() {
        let bookmarks = sample();
        assert!(
            matches!(folder(&bookmarks, &[1, 0]), Some(Bookmark::Folder { title, .. }) if title == "Projects")
        );
        assert!(folder(&bookmarks, &[0]).is_none());
        assert!(folder(&bookmarks, &[1, 4]).is_none());
        assert_eq!(
            folder_paths(&bookmarks),
            [
                (vec![1], "Work".to_owned()),
                (vec![1, 0], "Work › Projects".to_owned())
            ]
        );
        let titles: Vec<_> = all_pages(&bookmarks[1])
            .into_iter()
            .map(|page| page.title)
            .collect();
        assert_eq!(titles, ["Mail", "Board"]);
    }

    #[test]
    fn folders_are_made_renamed_and_removed_inside_others() {
        let mut bookmarks = sample();
        assert!(add_folder(&mut bookmarks, &[1, 0], "Old"));
        assert!(rename_folder(&mut bookmarks, &[1, 0, 0], "Archive"));
        assert_eq!(folder_paths(&bookmarks)[2].1, "Work › Projects › Archive");
        assert!(!add_folder(&mut bookmarks, &[0], "Not a folder"));
        assert!(!add_folder(&mut bookmarks, &[], "  "));
        assert!(remove_folder(&mut bookmarks, &[1, 0]));
        assert_eq!(folder_paths(&bookmarks).len(), 1);
    }

    #[test]
    fn pages_move_between_levels() {
        let mut bookmarks = sample();
        // From the top into a folder: the folder's index shifts as the page leaves.
        assert!(move_page(&mut bookmarks, &PagePlace::Top(0), &[1, 0]));
        let titles: Vec<_> = all_pages(&bookmarks[0])
            .into_iter()
            .map(|page| page.title)
            .collect();
        assert_eq!(titles, ["Mail", "Board", "Top"]);
        assert!(move_page(&mut bookmarks, &PagePlace::In(vec![0], 0), &[]));
        assert!(matches!(&bookmarks[1], Bookmark::Page(page) if page.title == "Mail"));
        assert!(!move_page(
            &mut bookmarks,
            &PagePlace::In(vec![0, 0], 9),
            &[]
        ));
    }

    #[test]
    fn a_page_in_a_folder_inside_a_folder_is_edited() {
        let mut bookmarks = sample();
        let place = PagePlace::In(vec![1, 0], 0);
        assert!(edit_page(
            &mut bookmarks,
            &place,
            " Kanban ",
            "https://kanban.example/"
        ));
        let pages = all_pages(&bookmarks[1]);
        assert_eq!(
            (pages[1].title.as_str(), pages[1].url.as_str()),
            ("Kanban", "https://kanban.example/")
        );
        assert!(!edit_page(
            &mut bookmarks,
            &PagePlace::Top(1),
            "x",
            "https://x.example/"
        ));
    }

    #[test]
    fn paths_read_from_forms() {
        assert_eq!(parse_path("1/0/2"), Some(vec![1, 0, 2]));
        assert_eq!(parse_path(""), Some(Vec::new()));
        assert_eq!(parse_path("1/x"), None);
        assert_eq!(path_text(&[1, 0, 2]), "1/0/2");
    }
}
