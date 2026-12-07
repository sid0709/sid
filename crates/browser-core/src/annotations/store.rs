//! Adding, editing and removing the annotations of a profile.

use super::*;

impl Annotations {
    pub fn is_empty(&self) -> bool {
        self.pages.is_empty()
    }

    /// The annotations of a page, in the order they were made.
    pub fn for_page(&self, address: &str) -> &[Annotation] {
        page_key(address)
            .and_then(|key| self.pages.iter().find(|page| page.url == key))
            .map_or(&[], |page| page.items.as_slice())
    }

    /// Whether a page has any.
    pub fn has_page(&self, address: &str) -> bool {
        !self.for_page(address).is_empty()
    }

    pub fn count(&self) -> usize {
        self.pages.iter().map(|page| page.items.len()).sum()
    }

    /// Keeps a highlight of `exact` on a page. The id it has; the id of the one that is there
    /// already when the same words were highlighted in the same place; none when the page is not a
    /// web page, nothing is highlighted, or there are too many.
    pub fn add(
        &mut self,
        address: &str,
        title: &str,
        (exact, prefix, suffix): (&str, &str, &str),
        color: HighlightColor,
        note: &str,
        now: u64,
    ) -> Option<u64> {
        let key = page_key(address)?;
        let exact = clipped(&quote(exact), LONGEST_EXACT);
        if exact.is_empty() {
            return None;
        }
        // The text around it is kept as the page script read it, spaces at the edges included.
        let prefix = tail(prefix, CONTEXT);
        let suffix = head(suffix, CONTEXT);
        let at = match self.pages.iter().position(|page| page.url == key) {
            Some(at) => at,
            None => {
                if self.pages.len() >= MAX_PAGES {
                    return None;
                }
                self.pages.push(PageAnnotations {
                    url: key,
                    title: clipped(title, LONGEST_TITLE),
                    items: Vec::new(),
                });
                self.pages.len() - 1
            }
        };
        if let Some(same) = self.pages[at]
            .items
            .iter()
            .find(|item| item.exact == exact && item.prefix == prefix && item.suffix == suffix)
        {
            return Some(same.id);
        }
        if self.pages[at].items.len() >= MAX_PER_PAGE {
            return None;
        }
        self.next_id += 1;
        let id = self.next_id;
        self.pages[at].items.push(Annotation {
            id,
            exact,
            prefix,
            suffix,
            note: clipped(note, LONGEST_NOTE),
            color,
            created_at: now,
        });
        Some(id)
    }

    fn find_mut(&mut self, id: u64) -> Option<&mut Annotation> {
        self.pages
            .iter_mut()
            .flat_map(|page| page.items.iter_mut())
            .find(|item| item.id == id)
    }

    /// The annotation with an id, and the page it is on.
    pub fn find(&self, id: u64) -> Option<(&PageAnnotations, &Annotation)> {
        self.pages.iter().find_map(|page| {
            page.items
                .iter()
                .find(|item| item.id == id)
                .map(|item| (page, item))
        })
    }

    pub fn set_note(&mut self, id: u64, note: &str) -> bool {
        self.find_mut(id).is_some_and(|item| {
            item.note = clipped(note, LONGEST_NOTE);
            true
        })
    }

    pub fn set_color(&mut self, id: u64, color: HighlightColor) -> bool {
        self.find_mut(id).is_some_and(|item| {
            item.color = color;
            true
        })
    }

    /// Removes one annotation; the page goes with its last.
    pub fn remove(&mut self, id: u64) -> bool {
        let Some(at) = self
            .pages
            .iter()
            .position(|page| page.items.iter().any(|item| item.id == id))
        else {
            return false;
        };
        self.pages[at].items.retain(|item| item.id != id);
        if self.pages[at].items.is_empty() {
            self.pages.remove(at);
        }
        true
    }

    /// Removes every annotation of a page.
    pub fn remove_page(&mut self, address: &str) -> bool {
        let Some(key) = page_key(address) else {
            return false;
        };
        let before = self.pages.len();
        self.pages.retain(|page| page.url != key);
        self.pages.len() != before
    }
}

/// The last `count` characters of a text.
fn tail(text: &str, count: usize) -> String {
    let characters: Vec<char> = text.chars().collect();
    characters[characters.len().saturating_sub(count)..]
        .iter()
        .collect()
}

/// The first `count` characters of a text.
fn head(text: &str, count: usize) -> String {
    text.chars().take(count).collect()
}
