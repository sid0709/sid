//! The bookmark manager's folder changes: a folder made at the top or inside another, renamed
//! or deleted with what it holds, and a bookmark moved into another folder.

use browser_core::bookmark_tree::{self, PagePlace};
use gpui::Context;

use super::BrowserWindow;

/// A change asked for on the bookmark manager page.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum BookmarkEdit {
    AddFolder {
        parent: Vec<usize>,
        title: String,
    },
    RenameFolder {
        path: Vec<usize>,
        title: String,
    },
    DeleteFolder(Vec<usize>),
    Move {
        page: PagePlace,
        to: Vec<usize>,
    },
    Edit {
        page: PagePlace,
        title: String,
        url: String,
    },
}

impl BookmarkEdit {
    pub(crate) fn parse<'a>(action: &str, field: &'a dyn Fn(&str) -> &'a str) -> Option<Self> {
        let title = || {
            let title = field("title").trim();
            (!title.is_empty() && title.len() <= 400).then(|| title.to_owned())
        };
        Some(match action {
            "bookmark-folder-add" => Self::AddFolder {
                parent: bookmark_tree::parse_path(field("parent"))?,
                title: title()?,
            },
            "bookmark-folder-rename" => Self::RenameFolder {
                path: bookmark_tree::parse_path(field("path")).filter(|path| !path.is_empty())?,
                title: title()?,
            },
            "bookmark-folder-delete" => Self::DeleteFolder(
                bookmark_tree::parse_path(field("value")).filter(|path| !path.is_empty())?,
            ),
            "bookmark-edit" => Self::Edit {
                page: place(field("page"))?,
                title: field("title").trim().chars().take(400).collect(),
                url: browser_core::navigation_address(field("url").trim())
                    .filter(|address| address != browser_core::NEW_TAB)?,
            },
            "bookmark-move" => Self::Move {
                page: place(field("page"))?,
                to: bookmark_tree::parse_path(field("to"))?,
            },
            _ => return None,
        })
    }
}

/// A bookmark's place as the page's form gives it: `t:3` at the top, `f:1/0:2` in a folder.
fn place(text: &str) -> Option<PagePlace> {
    if let Some(index) = text.strip_prefix("t:") {
        return Some(PagePlace::Top(index.parse().ok()?));
    }
    let (path, index) = text.strip_prefix("f:")?.rsplit_once(':')?;
    let path = bookmark_tree::parse_path(path).filter(|path| !path.is_empty())?;
    Some(PagePlace::In(path, index.parse().ok()?))
}

impl BrowserWindow {
    pub(crate) fn edit_bookmark_folders(&mut self, edit: BookmarkEdit, cx: &mut Context<Self>) {
        let bookmarks = &mut self.profile.bookmarks;
        let done = match &edit {
            BookmarkEdit::AddFolder { parent, title } => {
                bookmark_tree::add_folder(bookmarks, parent, title)
            }
            BookmarkEdit::RenameFolder { path, title } => {
                bookmark_tree::rename_folder(bookmarks, path, title)
            }
            BookmarkEdit::DeleteFolder(path) => bookmark_tree::remove_folder(bookmarks, path),
            BookmarkEdit::Move { page, to } => bookmark_tree::move_page(bookmarks, page, to),
            BookmarkEdit::Edit { page, title, url } => {
                bookmark_tree::edit_page(bookmarks, page, title, url)
            }
        };
        if done {
            self.save_profile();
            self.internal_pages.status("Bookmarks updated.", false);
        } else {
            self.internal_pages
                .status("The bookmarks changed meanwhile: nothing was done.", true);
        }
        self.publish_internal_pages(cx);
        self.refresh_settings_page();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_forms_become_folder_changes() {
        let form = |pairs: &'static [(&'static str, &'static str)]| {
            move |name: &str| {
                pairs
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map_or("", |(_, value)| *value)
            }
        };
        let add = form(&[("parent", "1/0"), ("title", " Archive ")]);
        assert_eq!(
            BookmarkEdit::parse("bookmark-folder-add", &add),
            Some(BookmarkEdit::AddFolder {
                parent: vec![1, 0],
                title: "Archive".into()
            })
        );
        let delete_top = form(&[("value", "")]);
        assert_eq!(
            BookmarkEdit::parse("bookmark-folder-delete", &delete_top),
            None
        );
        let moving = form(&[("page", "f:1/0:2"), ("to", "")]);
        assert_eq!(
            BookmarkEdit::parse("bookmark-move", &moving),
            Some(BookmarkEdit::Move {
                page: PagePlace::In(vec![1, 0], 2),
                to: Vec::new()
            })
        );
        assert_eq!(place("t:x"), None);
    }
}
