//! What the address bar offers while text is typed, from what the app itself knows: an answer
//! to a sum or a conversion, bookmarks and visited pages. Open tabs come from `MobileBrowser`,
//! and the search engine's own suggestions from `search_suggestion_url` and
//! `parse_search_suggestions`, which the platform fetches.

use std::collections::HashSet;

use browser_core::{bookmark_tree, instant_answer};

use super::{MobileLibrary, matches_words, words_of};
use crate::omnibox::display_host;

/// How many bookmarks and how many visited pages a query lists, as on desktop.
const BOOKMARKS: usize = 3;
const VISITS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileSuggestionKind {
    /// The answer to a sum or a unit conversion; `address` holds the answer, to copy.
    Answer,
    Bookmark,
    History,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileSuggestion {
    pub kind: MobileSuggestionKind,
    /// A page's title (its address when it has none), or the sum and its answer.
    pub title: String,
    /// The page's host.
    pub detail: String,
    /// What to open for a page; the answer for an answer.
    pub address: String,
}

#[uniffi::export]
impl MobileLibrary {
    /// Suggestions for what is typed: the answer if it is a sum, then bookmarks, then visited
    /// pages that were not already offered as bookmarks.
    pub fn suggest(&self, query: String) -> Vec<MobileSuggestion> {
        let query = query.trim();
        if query.is_empty() {
            return Vec::new();
        }
        let mut suggestions = Vec::new();
        if let Some(answer) = instant_answer(query) {
            suggestions.push(MobileSuggestion {
                kind: MobileSuggestionKind::Answer,
                title: format!("{query} = {answer}"),
                detail: String::new(),
                address: answer,
            });
        }
        let words = words_of(query);
        let state = self.state();
        let profile = &state.profile;
        let mut seen = HashSet::new();
        let bookmarks = profile
            .bookmarks
            .iter()
            .flat_map(bookmark_tree::all_pages)
            .filter(|page| {
                matches_words(&words, &page.title, &page.url) && seen.insert(page.url.clone())
            })
            .take(BOOKMARKS);
        for page in bookmarks {
            suggestions.push(suggestion(
                MobileSuggestionKind::Bookmark,
                page.title,
                page.url,
            ));
        }
        let visits = profile
            .history
            .iter()
            .filter(|page| {
                matches_words(&words, &page.title, &page.url) && seen.insert(page.url.clone())
            })
            .take(VISITS);
        for page in visits {
            suggestions.push(suggestion(
                MobileSuggestionKind::History,
                page.title.clone(),
                page.url.clone(),
            ));
        }
        suggestions
    }
}

fn suggestion(kind: MobileSuggestionKind, title: String, address: String) -> MobileSuggestion {
    MobileSuggestion {
        kind,
        title: if title.is_empty() {
            address.clone()
        } else {
            title
        },
        detail: display_host(address.clone()),
        address,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    fn library_in(folder: &Path) -> MobileLibrary {
        MobileLibrary::new(folder.join("library.json").to_string_lossy().into_owned())
    }

    #[test]
    fn typed_text_finds_an_answer_bookmarks_and_visits_without_repeating_a_page() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        library.toggle_bookmark("Rust book".into(), "https://doc.rust-lang.org/book/".into());
        library.record_visit("Rust book".into(), "https://doc.rust-lang.org/book/".into());
        library.record_visit("Rust forum".into(), "https://users.rust-lang.org/".into());
        library.record_visit(String::new(), "https://rust.example/".into());

        let found = library.suggest("rust".into());
        let kinds: Vec<_> = found.iter().map(|suggestion| suggestion.kind).collect();
        assert_eq!(
            kinds,
            [
                MobileSuggestionKind::Bookmark,
                MobileSuggestionKind::History,
                MobileSuggestionKind::History
            ]
        );
        assert_eq!(found[0].detail, "doc.rust-lang.org");
        assert_eq!(
            found[1].title, "https://rust.example/",
            "an untitled page shows its address"
        );
        assert_eq!(found[2].title, "Rust forum");

        let sum = library.suggest("2+2*3".into());
        assert_eq!(sum[0].kind, MobileSuggestionKind::Answer);
        assert_eq!(sum[0].address, "8");
        assert_eq!(sum[0].title, "2+2*3 = 8");
        assert!(library.suggest("  ".into()).is_empty());
        assert!(library.suggest("nothing at all".into()).is_empty());
    }

    #[test]
    fn a_query_lists_a_few_of_each_kind() {
        let folder = tempfile::tempdir().unwrap();
        let library = library_in(folder.path());
        for number in 0..10 {
            library.toggle_bookmark(
                format!("Page {number}"),
                format!("https://b{number}.example/"),
            );
            library.record_visit(
                format!("Page {number}"),
                format!("https://v{number}.example/"),
            );
        }
        let found = library.suggest("page".into());
        let count = |kind| {
            found
                .iter()
                .filter(|suggestion| suggestion.kind == kind)
                .count()
        };
        assert_eq!(count(MobileSuggestionKind::Bookmark), BOOKMARKS);
        assert_eq!(count(MobileSuggestionKind::History), VISITS);
    }
}
