use browser_core::SearchEngine;

use super::{PageSnapshot, controls::*};

pub(super) fn search(snap: &PageSnapshot) -> String {
    let defaults: Vec<_> = SearchEngine::ALL
        .into_iter()
        .map(|engine| (engine.key(), engine.name()))
        .collect();
    let address = card(&row(
        "Search engine used in the address bar",
        "Sid sends searches from the address bar to this service.",
        &form(
            "search-engine",
            "search",
            &select(
                "value",
                "Search engine",
                &defaults,
                snap.search_engine.key(),
            ),
            "Save",
        ),
    ));
    let preferences = &snap.preferences;
    let locals = [
        row_link("Tabs", "@tabs", "sid://inspect"),
        row_link("Bookmarks", "@bookmarks", "sid://bookmarks"),
        row_link("History", "@history", "sid://history"),
    ]
    .concat();
    let options: String = preferences
        .site_searches
        .iter()
        .map(|search| {
            let is_default = preferences.default_site_search == search.keyword;
            let make_default = if is_default {
                r#"<span class="detail">Default search engine</span>"#.into()
            } else {
                submit(
                    "site-search-default",
                    &search.keyword,
                    "search",
                    "Make default",
                )
            };
            row(
                &search.name,
                &format!("{} · {}", search.keyword, search.template),
                &format!(
                    r#"<div class="form-controls">{make_default}{}</div>"#,
                    submit("site-search-remove", &search.keyword, "search", "Remove"),
                ),
            )
        })
        .collect();
    let add = row(
        "Add or update a shortcut",
        "Use the same keyword to update a shortcut. Use %s in the query string to insert your search.",
        &form(
            "site-search",
            "search",
            &[
                input("title", "Name", "", "Name"),
                input("keyword", "Shortcut", "", "@example"),
                input("value", "Search URL", "", "https://example.com/?q=%s"),
            ]
            .concat(),
            "Save",
        ),
    );
    let reset = if preferences.site_searches.is_empty() {
        String::new()
    } else {
        row(
            "Reset site searches",
            "",
            &confirm(
                "site-search-reset",
                "confirm",
                "search",
                "Reset",
                "Remove all custom search shortcuts?",
            ),
        )
    };
    address
        + &group(
            "Site search",
            "Type a keyword and your search in the address bar.",
            &(locals + &options + &add + &reset),
        )
}
