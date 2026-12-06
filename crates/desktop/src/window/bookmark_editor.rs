use browser_core::{Bookmark, Link, NEW_TAB, navigation_address};
use gpui::{ClipboardItem, Context, PromptLevel, Window};

use crate::chrome::popup::Popup;

use super::BrowserWindow;

const MIME: &str = "sid/bookmark:";

impl BrowserWindow {
    pub(crate) fn edit_bookmark(
        &mut self,
        target: Option<(usize, Option<usize>)>,
        folder: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (popup, title, address) = if let Some((index, child)) = target {
            let Some(bookmark) = self.bookmark_link(index, child) else {
                return;
            };
            (
                Popup::EditBookmark(index, child),
                bookmark.title.clone(),
                bookmark.url.clone(),
            )
        } else {
            let tab = self.tabs.active().filter(|tab| tab.address != NEW_TAB);
            (
                Popup::NewBookmark(folder),
                tab.map_or_else(String::new, |tab| tab.label().to_owned()),
                tab.map_or_else(String::new, |tab| tab.address.clone()),
            )
        };
        self.bookmark_url
            .update(cx, |input, cx| input.set_text(address, cx));
        self.begin_input(popup, &title, window, cx);
    }

    pub(super) fn submit_bookmark_editor(
        &mut self,
        target: Option<(usize, Option<usize>)>,
        folder: Option<usize>,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = self.bookmark_url.read(cx).text().trim();
        let address = navigation_address(input)
            .or_else(|| navigation_address(&format!("https://{input}")))
            .filter(|address| address != NEW_TAB);
        let Some(address) = address else {
            drop(window.prompt(
                PromptLevel::Warning,
                crate::locale::t("Enter a valid bookmark address"),
                None,
                &[crate::locale::t("OK")],
                cx,
            ));
            return;
        };
        let title = if title.is_empty() {
            address.clone()
        } else {
            title
        };
        let page = Link::new(title, address);
        if let Some((index, child)) = target {
            match (self.profile.bookmarks.get_mut(index), child) {
                (Some(Bookmark::Page(target)), None) => *target = page,
                (Some(Bookmark::Folder { pages, .. }), Some(index)) => {
                    let Some(target) = pages.get_mut(index) else {
                        return;
                    };
                    *target = page;
                }
                _ => return,
            }
        } else if !self.insert_bookmark(Bookmark::Page(page), folder) {
            return;
        }
        self.save_profile();
        self.close_popup(window, cx);
    }

    pub(crate) fn bookmark_link(&self, index: usize, child: Option<usize>) -> Option<&Link> {
        match (self.profile.bookmarks.get(index)?, child) {
            (Bookmark::Page(page), None) => Some(page),
            (Bookmark::Folder { pages, .. }, Some(index)) => pages.get(index),
            _ => None,
        }
    }

    pub(crate) fn copy_bookmark(
        &mut self,
        index: usize,
        child: Option<usize>,
        cut: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let item = match child {
            Some(_) => self
                .bookmark_link(index, child)
                .cloned()
                .map(Bookmark::Page),
            None => self.profile.bookmarks.get(index).cloned(),
        };
        let Some(item) = item else { return };
        let text = match &item {
            Bookmark::Page(page) => page.url.clone(),
            Bookmark::Folder { title, .. } => title.clone(),
        };
        if let Ok(json) = serde_json::to_string(&item) {
            cx.write_to_clipboard(ClipboardItem::new_string_with_metadata(
                text,
                format!("{MIME}{json}"),
            ));
            if cut {
                self.remove_bookmark(index, child);
                self.save_profile();
            }
        }
        self.close_popup(window, cx);
    }

    pub(crate) fn bookmark_clipboard(cx: &gpui::App) -> Option<Bookmark> {
        let item = cx.read_from_clipboard()?;
        if let Some(bookmark) = item
            .metadata()
            .and_then(|metadata| metadata.strip_prefix(MIME))
            .and_then(|json| serde_json::from_str(json).ok())
        {
            return normalize_bookmark(bookmark);
        }
        let address =
            navigation_address(item.text()?.trim()).filter(|address| address != NEW_TAB)?;
        Some(Bookmark::Page(Link::new(address.clone(), address)))
    }

    pub(crate) fn paste_bookmark(
        &mut self,
        folder: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(bookmark) = Self::bookmark_clipboard(cx)
            && self.insert_bookmark(bookmark, folder)
        {
            self.save_profile();
        }
        self.close_popup(window, cx);
    }

    fn insert_bookmark(&mut self, bookmark: Bookmark, folder: Option<usize>) -> bool {
        match (folder, bookmark) {
            (Some(index), Bookmark::Page(page)) => {
                let Some(Bookmark::Folder { pages, .. }) = self.profile.bookmarks.get_mut(index)
                else {
                    return false;
                };
                pages.push(page);
            }
            (None, bookmark) => self.profile.bookmarks.push(bookmark),
            (Some(_), Bookmark::Folder { .. }) => return false,
        }
        true
    }
}

fn normalize_bookmark(bookmark: Bookmark) -> Option<Bookmark> {
    fn normalize(page: Link) -> Option<Link> {
        let url = navigation_address(&page.url).filter(|address| address != NEW_TAB)?;
        Some(Link::new(page.title, url))
    }
    match bookmark {
        Bookmark::Page(page) => normalize(page).map(Bookmark::Page),
        Bookmark::Folder {
            title,
            pages,
            folders,
        } => Some(Bookmark::Folder {
            title,
            pages: pages.into_iter().filter_map(normalize).collect(),
            folders: folders.into_iter().filter_map(normalize_bookmark).collect(),
        }),
    }
}
