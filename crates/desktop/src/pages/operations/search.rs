use browser_core::{BrowserPreferences, SiteSearch};

use super::Field;

pub(super) fn change(prefs: &mut BrowserPreferences, action: &str, field: Field<'_>) -> bool {
    let value = field("value");
    match action {
        "site-search" => save(prefs, field),
        "site-search-remove" if prefs.default_site_search != value => {
            prefs
                .edit_site_searches()
                .retain(|entry| entry.keyword != value);
            true
        }
        "site-search-default"
            if prefs
                .site_searches()
                .iter()
                .any(|entry| entry.keyword == value) =>
        {
            prefs.default_site_search = value.into();
            true
        }
        "site-search-reset" if value == "confirm" => {
            prefs.site_searches.clear();
            prefs.site_searches_initialized = false;
            prefs.default_site_search.clear();
            true
        }
        _ => false,
    }
}

fn save(prefs: &mut BrowserPreferences, field: Field<'_>) -> bool {
    let Some(search) = SiteSearch::new(field("title"), field("keyword"), field("value")) else {
        return false;
    };
    let original = field("original");
    let entries = prefs.site_searches();
    let existing = entries.iter().position(|entry| entry.keyword == original);
    let duplicate = entries.iter().any(|entry| entry.keyword == search.keyword);
    if original != search.keyword && duplicate {
        return false;
    }
    match existing {
        Some(index) => {
            if prefs.default_site_search == original {
                prefs.default_site_search.clone_from(&search.keyword);
            }
            prefs.edit_site_searches()[index] = search;
        }
        None if original.is_empty() && entries.len() < 50 => {
            prefs.edit_site_searches().push(search)
        }
        _ => return false,
    }
    true
}
