use std::collections::HashSet;

use super::{Bookmark, Link, Profile};
use crate::{NEW_TAB, web_address};

impl Profile {
    /// Merge the supported data into this profile without changing existing entries.
    pub fn import_browser_data(
        &mut self,
        source: String,
        bookmarks: Vec<Link>,
        history: Vec<Link>,
    ) -> (usize, usize) {
        let mut known_bookmarks = self
            .bookmarks
            .iter()
            .flat_map(|entry| match entry {
                Bookmark::Page(page) => std::slice::from_ref(page),
                Bookmark::Folder { pages, .. } => pages.as_slice(),
            })
            .map(|page| page.url.clone())
            .collect();
        let pages: Vec<_> = unique(bookmarks, &mut known_bookmarks).collect();
        let added_bookmarks = pages.len();
        if !pages.is_empty() {
            self.bookmarks.push(Bookmark::Folder {
                title: source,
                pages,
                folders: Vec::new(),
            });
        }

        let capacity = super::HISTORY_LIMIT.saturating_sub(self.history.len());
        let mut known_history = self.history.iter().map(|page| page.url.clone()).collect();
        let before = self.history.len();
        self.history
            .extend(unique(history, &mut known_history).take(capacity));
        (added_bookmarks, self.history.len() - before)
    }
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
