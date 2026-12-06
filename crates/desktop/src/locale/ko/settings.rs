//! Korean for the Settings pages and the pages inside them (history, bookmarks, downloads, the
//! system pages), in the words Chrome, Edge and Whale use in their Settings.
//!
//! A text is looked up by its English as the source writes it, exactly, so a changed English
//! sentence has no Korean until its entry here changes with it. The test
//! `every_settings_word_has_its_korean` (in `locale.rs`) draws the pages and reads the source to
//! say which are missing. Names of products and technologies stay as they are, and their entries
//! say so (`"Chromium" => "Chromium"`).

mod browsing;
mod common;
mod privacy;
mod system;
mod you;

/// The Korean for an English text of a Settings page.
pub(super) fn word(english: &str) -> Option<&'static str> {
    common::word(english)
        .or_else(|| you::word(english))
        .or_else(|| browsing::word(english))
        .or_else(|| privacy::word(english))
        .or_else(|| system::word(english))
}

/// Korean words to find a Settings page by, beside the English words of its entry.
pub(super) fn terms(page: &str) -> Option<&'static str> {
    Some(match page {
        _ => return None,
    })
}
