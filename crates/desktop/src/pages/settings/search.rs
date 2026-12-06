use browser_core::{SearchEngine, SiteSearch};

use super::{PageSnapshot, controls::*, esc};
use crate::locale::t;

pub(super) fn search(snap: &PageSnapshot) -> String {
    let preferences = &snap.preferences;
    let searches = preferences.site_searches();
    let current = preferences.default_site_search.as_str();
    let address = default_engine(snap.search_engine, &searches, current);
    let mut rows = row(
        "Site search",
        "Type a shortcut in the address bar and press Tab to search that site. %s in the address is where your words go.",
        &editor(None),
    );
    for (name, keyword, href) in [
        ("Tabs", "@tabs", "sid://settings/system/inspect"),
        ("Bookmarks", "@bookmarks", "sid://settings/bookmarks"),
        ("History", "@history", "sid://settings/history"),
    ] {
        rows.push_str(&row_link(name, data(keyword), href));
    }
    for search in searches.iter() {
        rows.push_str(&search_row(search, current == search.keyword));
    }
    rows.push_str(&row(
        "Put back the ones Sid starts with",
        "",
        &confirm(
            "site-search-reset",
            "confirm",
            "search",
            "Reset",
            "Replace your site searches with Sid’s defaults?",
        ),
    ));
    let suggestions = if snap.guest {
        String::new()
    } else {
        card(&row(
            "Search suggestions",
            "What you type in the address is sent to the search engine, which suggests searches. Never from a private window, nor from a profile that uses a proxy.",
            &switch(
                "search-suggestions",
                "search",
                "Search suggestions",
                preferences.search_suggestions,
            ),
        ))
    };
    let discovered = if !snap.guest && !preferences.inactive_searches.is_empty() {
        let mut rows = row(
            "Inactive shortcuts",
            "Sites you visited that have a search of their own.",
            "",
        );
        for entry in &preferences.inactive_searches {
            rows.push_str(&row(
                &entry.name,
                &entry.host,
                &format!(
                    r#"<div class="form-controls">{}{}</div>"#,
                    submit("site-search-activate", &entry.host, "search", "Activate"),
                    icon_submit(
                        "site-search-dismiss",
                        &entry.host,
                        "search",
                        "Delete",
                        "xmark",
                        false
                    ),
                ),
            ));
        }
        card(&rows)
    } else {
        String::new()
    };
    let private = if snap.guest {
        String::new()
    } else {
        private_engine(preferences.private_search_engine)
    };
    address + &private + &suggestions + &card(&rows) + &discovered
}

/// The engine that private windows search with. Following the address bar's own is the default.
fn private_engine(engine: Option<SearchEngine>) -> String {
    let label = "Search engine in private windows";
    let mut options = vec![("same", Text::Words("Same as the address bar"))];
    options.extend(
        SearchEngine::ALL
            .into_iter()
            .map(|engine| (engine.key(), data(engine.name()))),
    );
    let selected = engine.map_or("same", SearchEngine::key);
    card(&row(
        label,
        "What private windows search with. Keep the address bar's engine to follow it.",
        &popup("private-search-engine", "search", label, &options, selected),
    ))
}

fn default_engine(engine: SearchEngine, searches: &[SiteSearch], current: &str) -> String {
    let mut options: Vec<_> = SearchEngine::ALL
        .into_iter()
        .map(|engine| (engine.key().to_owned(), data(engine.name())))
        .collect();
    options.extend(
        searches
            .iter()
            .filter(|search| {
                search.keyword == current
                    || !SearchEngine::ALL
                        .into_iter()
                        .any(|engine| search.template == format!("{}?q=%s", engine.endpoint()))
            })
            .map(|search| (format!("site:{}", search.keyword), data(&search.name))),
    );
    let options: Vec<_> = options
        .iter()
        .map(|(key, label)| (key.as_str(), label.clone()))
        .collect();
    let custom = format!("site:{current}");
    let selected = if options.iter().any(|(key, _)| *key == custom) {
        &custom
    } else {
        engine.key()
    };
    let label = "Search engine used in the address bar";
    card(&row(
        label,
        "What you type that is not an address is searched for here. Any site search below can be the default.",
        &popup("search-engine", "search", label, &options, selected),
    ))
}

fn search_row(search: &SiteSearch, default: bool) -> String {
    let detail = if default {
        phrase("Default · {} — {}", &[&search.keyword, &search.template])
    } else {
        Text::Data(format!("{} — {}", search.keyword, search.template).into())
    };
    let make_default = if default {
        String::new()
    } else {
        submit(
            "site-search-default",
            &search.keyword,
            "search",
            "Make Default",
        )
    };
    row(
        &search.name,
        detail,
        &format!(
            r#"<div class="form-controls">{make_default}{}{}</div>"#,
            editor(Some(search)),
            icon_submit(
                "site-search-remove",
                &search.keyword,
                "search",
                "Delete",
                "trash",
                default
            ),
        ),
    )
}

fn editor(search: Option<&SiteSearch>) -> String {
    let (button, title, glyph) = if search.is_some() {
        ("Edit…", "Edit site search", Some("pencil"))
    } else {
        ("Add…", "Add a site search", None)
    };
    let field =
        |name, label: &'static str, value, placeholder: &'static str, hint: &'static str| {
            format!(
                r#"<label>{}{}</label><small>{}</small>"#,
                esc(t(label)),
                input(name, label, value, placeholder),
                esc(t(hint)),
            )
        };
    let name = search.map_or("", |entry| entry.name.as_str());
    let keyword = search.map_or("", |entry| entry.keyword.as_str());
    let template = search.map_or("", |entry| entry.template.as_str());
    let fields = [
        field(
            "title",
            "Name",
            name,
            "",
            "Its name, as the address shows it.",
        ),
        field(
            "keyword",
            "Shortcut",
            keyword,
            "",
            "The shortcut you type before Tab.",
        ),
        field(
            "value",
            "Address",
            template,
            "https://",
            "The search address, with %s where your words go.",
        ),
    ]
    .concat();
    let action = action("site-search", "search");
    let content = format!(
        r#"<form method="post" action="{action}" data-search-edit><!--sid-form-token-->{}<div class="sheet-fields">{fields}</div><div class="sheet-actions">{}<button class="button primary" type="submit">{}</button></div></form>"#,
        hidden("original", keyword),
        cancel_button(),
        esc(t(if search.is_some() { "Save" } else { "Add" })),
    );
    sheet(button, title, "", &content, glyph)
}
