use browser_core::{Bookmark, Link, NEW_TAB, navigation_address};
use gpui::Context;

use super::BrowserWindow;

impl BrowserWindow {
    pub(super) fn bookmark_tabs_named(&mut self, title: String, cx: &mut Context<Self>) {
        // The picked tabs, when the folder was asked for them.
        let only = std::mem::take(&mut self.tab_drag.bookmark_only);
        let pages: Vec<_> = self
            .tabs
            .iter()
            .filter(|tab| only.is_empty() || only.contains(&tab.id))
            .filter_map(|tab| {
                let url = navigation_address(&tab.address).filter(|url| url != NEW_TAB)?;
                Some(Link::new(tab.label(), url))
            })
            .collect();
        if !pages.is_empty() {
            self.profile.bookmarks.push(Bookmark::Folder {
                title,
                pages,
                folders: Vec::new(),
            });
            self.save_profile();
            cx.notify();
        }
    }

    pub(crate) fn bookmark_into_folder(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let Some(url) = navigation_address(&tab.address).filter(|url| url != NEW_TAB) else {
            return;
        };
        let Some(Bookmark::Folder { pages, .. }) = self.profile.bookmarks.get_mut(index) else {
            return;
        };
        if !pages.iter().any(|page| page.url == url) {
            pages.push(Link::new(tab.label(), url));
            self.save_profile();
            cx.notify();
        }
    }

    pub(crate) fn rename_bookmark(&mut self, index: usize, child: Option<usize>, name: String) {
        match (self.profile.bookmarks.get_mut(index), child) {
            (Some(Bookmark::Page(page)), None) => page.title = name,
            (Some(Bookmark::Folder { title, .. }), None) => *title = name,
            (Some(Bookmark::Folder { pages, .. }), Some(child)) => {
                if let Some(page) = pages.get_mut(child) {
                    page.title = name;
                }
            }
            _ => {}
        }
    }

    pub(crate) fn remove_bookmark(
        &mut self,
        index: usize,
        child: Option<usize>,
    ) -> Option<Bookmark> {
        if let Some(child) = child {
            let Bookmark::Folder { pages, .. } = self.profile.bookmarks.get_mut(index)? else {
                return None;
            };
            return (child < pages.len()).then(|| Bookmark::Page(pages.remove(child)));
        }
        (index < self.profile.bookmarks.len()).then(|| self.profile.bookmarks.remove(index))
    }

    pub(crate) fn move_bookmark(
        &mut self,
        source: usize,
        child: Option<usize>,
        destination: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        if destination == Some(source)
            || !matches!(
                (self.profile.bookmarks.get(source), child),
                (Some(Bookmark::Page(_)), None) | (Some(Bookmark::Folder { .. }), Some(_))
            )
        {
            return;
        }
        if let Some(destination) = destination
            && !matches!(
                self.profile.bookmarks.get(destination),
                Some(Bookmark::Folder { .. })
            )
        {
            return;
        }
        let Some(Bookmark::Page(page)) = self.remove_bookmark(source, child) else {
            return;
        };
        let destination =
            destination.map(|index| index - usize::from(child.is_none() && source < index));
        if let Some(Bookmark::Folder { pages, .. }) =
            destination.and_then(|index| self.profile.bookmarks.get_mut(index))
        {
            if !pages.iter().any(|existing| existing.url == page.url) {
                pages.push(page);
            }
        } else {
            self.profile.bookmarks.push(Bookmark::Page(page));
        }
        self.dismiss_popup();
        self.save_profile();
        cx.notify();
    }
}
