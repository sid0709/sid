//! Settings > Search Engine in GPUI: the engine the address bar searches with and the one private
//! windows do, suggestions, the site searches (each to make the default, edit in a sheet or
//! delete), and the shortcuts found on sites visited. Its rows, words and changes are the page's
//! (`pages/settings/search.rs`).

use browser_core::{SearchEngine, SiteSearch};
use design_ui::Labeled;
use gpui::{AnyElement, Context, SharedString, prelude::*, px};

use super::{
    Look,
    forms::{icon_button, primary_button, sheet as sheet_over},
    parts::{button, card, link_row, plain, row},
    wire::{
        button_row, close_sheet, confirm_sheet, form_field, go, menu_for, open_sheet, send_form,
        set, switch_row,
    },
};
use crate::{
    locale::{phrase, t},
    pages::PageSnapshot,
    window::{BrowserWindow, SettingsForm},
};

/// The sheet that edits the site search with the shortcut after this, or adds one when none is.
const EDIT: &str = "site-search:";
/// The question before the site searches are put back as Sid starts with them.
const RESET: &str = "site-search-reset";

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let preferences = &snap.preferences;
    let searches = preferences.site_searches();
    let current = preferences.default_site_search.as_str();
    let mut cards = vec![default_engine(
        look,
        cx,
        snap.search_engine,
        &searches,
        current,
    )];
    if !snap.guest {
        cards.push(private_engine(look, cx, preferences.private_search_engine));
        cards.push(
            card(
                look.tk,
                vec![switch_row(
                    look,
                    cx,
                    "search-suggestions",
                    (
                        "Search suggestions",
                        Some(t("What you type in the address is sent to the search engine, which suggests searches. Never from a private window, nor from a profile that uses a proxy.").into()),
                    ),
                    preferences.search_suggestions,
                )],
            )
            .into_any_element(),
        );
    }
    cards.push(site_searches(look, cx, &searches, current));
    if !snap.guest && !preferences.inactive_searches.is_empty() {
        let (tk, medium) = (look.tk, look.medium);
        let mut rows = vec![row(
            tk,
            medium,
            t("Inactive shortcuts"),
            Some(t("Sites you visited that have a search of their own.").into()),
            Vec::new(),
        )];
        for (index, entry) in preferences.inactive_searches.iter().enumerate() {
            let activate = button(
                tk,
                medium,
                ("site-search-activate", index),
                t("Activate"),
                set(cx, "site-search-activate", entry.host.clone()),
            );
            let dismiss = icon_button(
                tk,
                ("site-search-dismiss", index),
                "xmark",
                set(cx, "site-search-dismiss", entry.host.clone()),
            );
            rows.push(row(
                tk,
                medium,
                entry.name.clone(),
                Some(entry.host.clone().into()),
                vec![activate.into_any_element(), dismiss.into_any_element()],
            ));
        }
        cards.push(card(tk, rows).into_any_element());
    }
    cards
}

/// The engine the address bar searches with: one of Sid's, or a site search made the default.
fn default_engine(
    look: &Look,
    cx: &Context<BrowserWindow>,
    engine: SearchEngine,
    searches: &[SiteSearch],
    current: &str,
) -> AnyElement {
    let mut options: Vec<(String, SharedString)> = SearchEngine::ALL
        .into_iter()
        .map(|engine| (engine.key().to_owned(), engine.name().into()))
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
            .map(|search| {
                (
                    format!("site:{}", search.keyword),
                    search.name.clone().into(),
                )
            }),
    );
    let custom = format!("site:{current}");
    let selected = if options.iter().any(|(key, _)| *key == custom) {
        custom.as_str()
    } else {
        engine.key()
    };
    let menu = menu_for(
        look,
        cx,
        ("search-engine".into(), "search-engine"),
        Vec::new(),
        &options,
        selected,
    );
    card(
        look.tk,
        vec![row(
            look.tk,
            look.medium,
            t("Search engine used in the address bar"),
            Some(t("What you type that is not an address is searched for here. Any site search below can be the default.").into()),
            vec![menu.into_any_element()],
        )],
    )
    .into_any_element()
}

/// The engine private windows search with; following the address bar's own is the default.
fn private_engine(
    look: &Look,
    cx: &Context<BrowserWindow>,
    engine: Option<SearchEngine>,
) -> AnyElement {
    let mut options: Vec<(&'static str, SharedString)> =
        vec![("same", t("Same as the address bar").into())];
    options.extend(
        SearchEngine::ALL
            .into_iter()
            .map(|engine| (engine.key(), engine.name().into())),
    );
    let menu = menu_for(
        look,
        cx,
        ("private-search-engine".into(), "private-search-engine"),
        Vec::new(),
        &options,
        engine.map_or("same", SearchEngine::key),
    );
    card(
        look.tk,
        vec![row(
            look.tk,
            look.medium,
            t("Search engine in private windows"),
            Some(
                t("What private windows search with. Keep the address bar's engine to follow it.")
                    .into(),
            ),
            vec![menu.into_any_element()],
        )],
    )
    .into_any_element()
}

/// The site searches: Sid's own shortcuts, each site search with its buttons, and the way back
/// to the ones Sid starts with.
fn site_searches(
    look: &Look,
    cx: &Context<BrowserWindow>,
    searches: &[SiteSearch],
    current: &str,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let add = button(
        tk,
        medium,
        "site-search-add",
        t("Add…"),
        open_sheet(cx, EDIT),
    );
    let mut rows = vec![row(
        tk,
        medium,
        t("Site search"),
        Some(t("Type a shortcut in the address bar and press Tab to search that site. %s in the address is where your words go.").into()),
        vec![add.into_any_element()],
    )];
    for (index, (name, keyword, href)) in [
        ("Tabs", "@tabs", "sid://settings/system/inspect"),
        ("Bookmarks", "@bookmarks", "sid://settings/bookmarks"),
        ("History", "@history", "sid://settings/history"),
    ]
    .into_iter()
    .enumerate()
    {
        rows.push(link_row(
            tk,
            medium,
            ("site-search-own", index),
            (t(name).into(), Some(keyword.into())),
            None,
            go(cx, href),
        ));
    }
    for (index, search) in searches.iter().enumerate() {
        let default = search.keyword == current;
        let detail: SharedString = if default {
            phrase("Default · {} — {}", &[&search.keyword, &search.template]).into()
        } else {
            format!("{} — {}", search.keyword, search.template).into()
        };
        let mut controls = Vec::new();
        if !default {
            controls.push(
                button(
                    tk,
                    medium,
                    ("site-search-default", index),
                    t("Make Default"),
                    set(cx, "site-search-default", search.keyword.clone()),
                )
                .into_any_element(),
            );
        }
        controls.push(
            icon_button(
                tk,
                ("site-search-edit", index),
                "pencil",
                open_sheet(cx, format!("{EDIT}{}", search.keyword)),
            )
            .into_any_element(),
        );
        controls.push(
            icon_button(
                tk,
                ("site-search-remove", index),
                "trash",
                set(cx, "site-search-remove", search.keyword.clone()),
            )
            .disabled(default)
            .into_any_element(),
        );
        rows.push(row(tk, medium, search.name.clone(), Some(detail), controls));
    }
    rows.push(button_row(
        look,
        "site-search-reset",
        ("Put back the ones Sid starts with", None),
        "Reset",
        open_sheet(cx, RESET),
    ));
    card(tk, rows).into_any_element()
}

/// The sheet open over Search Engine, if one is: the question before the reset, or a site search
/// being edited or added.
pub(super) fn sheet(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let open = look.browser.settings_sheet.as_ref()?;
    if open.as_ref() == RESET {
        return Some(confirm_sheet(
            look,
            cx,
            ("site-search-reset", "confirm"),
            ("Reset", "Replace your site searches with Sid’s defaults?"),
        ));
    }
    let keyword = open.strip_prefix(EDIT)?;
    let searches = snap.preferences.site_searches();
    let search = searches.iter().find(|search| search.keyword == keyword);
    let (name, template) = search.map_or(("", ""), |search| {
        (search.name.as_str(), search.template.as_str())
    });
    let form = SettingsForm {
        id: open.clone(),
        key: "site-search",
        fixed: vec![("original", keyword.to_owned().into())],
        fields: vec![
            ("title", name.to_owned().into()),
            ("keyword", keyword.to_owned().into()),
            ("value", template.to_owned().into()),
        ],
    };
    let (tk, medium) = (look.tk, look.medium);
    let field = |name, placeholder, label, hint| {
        Labeled::new(
            plain(tk),
            t(label),
            form_field(look, cx, &form, (name, placeholder, px(384.))),
        )
        .hint(t(hint))
        .into_any_element()
    };
    let body = vec![
        field("title", "", "Name", "Its name, as the address shows it."),
        field(
            "keyword",
            "",
            "Shortcut",
            "The shortcut you type before Tab.",
        ),
        field(
            "value",
            "https://",
            "Address",
            "The search address, with %s where your words go.",
        ),
    ];
    let edited = search.is_some();
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(
            tk,
            medium,
            "sheet-save",
            t(if edited { "Save" } else { "Add" }),
            send_form(cx, &form),
        )
        .into_any_element(),
    ];
    let title = if edited {
        "Edit site search"
    } else {
        "Add a site search"
    };
    Some(sheet_over(tk, (t(title).into(), None), body, actions).into_any_element())
}
