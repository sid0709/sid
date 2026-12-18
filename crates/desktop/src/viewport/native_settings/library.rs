//! Settings > History in GPUI, and the parts it shares with Bookmarks (`bookmarks.rs`): clearing
//! the history (straight away on its own address, `history/clear`), the index of page text and
//! the sites kept out of it, asking Sid about the history, and the pages day by day, narrowed by
//! what is typed and shown a part at a time. Its rows, words and changes are the page's
//! (`pages/settings/library.rs`, `history_days.rs`).

mod bookmarks;

use gpui::{AnyElement, ClickEvent, Context, SharedString, prelude::*, px};

use super::{
    Look,
    parts::{button, card, group, link_row, row},
    wire::{button_row, confirm_sheet, form_field, form_row, go, open_sheet, set, turned},
};
use crate::{
    locale::{phrase, t},
    pages::{PageSnapshot, settings_shared::day_heading},
    window::{BrowserWindow, SettingsForm},
};

pub(super) use bookmarks::{render as bookmarks, sheet as bookmarks_sheet};

/// How many pages of a long list are shown at a time: Show more shows as many again.
const STEP: usize = 200;
/// How many parts of a list are shown beyond the first, picked in the window by the list's name.
const SHOWN: &str = "library-shown";
/// The questions before the history, or the text kept of its pages, goes.
const CLEAR: &str = "history-clear";
const CLEAR_INDEX: &str = "history-text-clear";

pub(super) fn history(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    let clearing = look
        .browser
        .settings_address()
        .is_some_and(|address| path_of(address) == "history/clear");
    let any = snap.history_len() > 0;
    let mut cards = Vec::new();
    if any {
        let clear = if clearing {
            set(cx, "clear-history", "confirm")
        } else {
            open_sheet(cx, CLEAR)
        };
        cards.push(
            card(
                tk,
                vec![row(
                    tk,
                    medium,
                    t("Clear browsing history"),
                    None,
                    vec![
                        button(tk, medium, "clear-history", t("Clear history"), clear)
                            .into_any_element(),
                    ],
                )],
            )
            .into_any_element(),
        );
        if clearing {
            let back = link_row(
                tk,
                medium,
                "history-back",
                (t("Back to History").into(), None),
                None,
                go(cx, "sid://settings/history"),
            );
            cards.push(card(tk, vec![back]).into_any_element());
            return cards;
        }
    }
    if !snap.guest {
        cards.push(index(snap, look, cx));
    }
    if !snap.preferences.ai_off && !snap.guest && any {
        let detail = if snap.preferences.history_text.enabled {
            "When you ask, Sid shares matching excerpts and visit details with your selected AI model."
        } else {
            "Describe a page you saw before. Sid looks at the titles, addresses and days of your history, never at the pages themselves."
        };
        let ask = SettingsForm {
            id: "history-ask".into(),
            key: "history-ask",
            fixed: Vec::new(),
            fields: vec![("value", SharedString::default())],
        };
        let field = ("value", t("The article about … I read last week"), px(260.));
        let asking = form_row(
            look,
            cx,
            ("Ask Sid about your history", Some(t(detail).into())),
            &ask,
            &[field],
            "Ask",
        );
        cards.push(card(tk, vec![asking]).into_any_element());
    }
    cards.extend(days(snap, look, cx));
    cards
}

/// The index of the text of visited pages: turning it on or off, the sites kept out of it, and
/// what it takes on this device.
fn index(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let settings = &snap.preferences.history_text;
    let action = if settings.enabled {
        "Pause indexing"
    } else if snap.history_index_bytes > 0 {
        "Resume indexing"
    } else {
        "Turn on"
    };
    let excluded = SettingsForm {
        id: "history-text-exclude".into(),
        key: "history-text-exclude",
        fixed: Vec::new(),
        fields: vec![("value", settings.excluded_hosts.join(", ").into())],
    };
    let clear = button(
        tk,
        medium,
        "history-text-clear",
        t("Clear index"),
        open_sheet(cx, CLEAR_INDEX),
    );
    card(
        tk,
        vec![
            button_row(
                look,
                "history-text",
                (
                    "Let Sid search the text of pages I visit",
                    Some(t("Sid keeps readable page text on this device for 30 days. Private and guest visits are excluded.").into()),
                ),
                action,
                set(cx, "history-text", turned(settings.enabled)),
            ),
            form_row(
                look,
                cx,
                (
                    "Sites to exclude from page text search",
                    Some(t("Separate sites with a comma. Sid also excludes their subdomains.").into()),
                ),
                &excluded,
                &[("value", "example.com", px(220.))],
                "Save",
            ),
            row(
                tk,
                medium,
                t("Page text index"),
                Some(phrase("{} KB on this device", &[&snap.history_index_bytes.div_ceil(1024)]).into()),
                vec![clear.into_any_element()],
            ),
        ],
    )
    .into_any_element()
}

/// The pages day by day, narrowed by what is typed, a part at a time.
fn days(snap: &PageSnapshot, look: &Look, cx: &Context<BrowserWindow>) -> Vec<AnyElement> {
    let (tk, medium) = (look.tk, look.medium);
    if snap.history_len() == 0 {
        return vec![
            card(
                tk,
                vec![row(tk, medium, t("History is empty"), None, Vec::new())],
            )
            .into_any_element(),
        ];
    }
    let (search, words) = filter(look, cx, "history", t("Search history"));
    let limit = limit(look, "history");
    let now = crate::window::local_now();
    let mut shown: Vec<(String, AnyElement)> = Vec::new();
    let mut more = false;
    for (index, (title, address, at)) in snap.visits().enumerate() {
        let Some(address) = browser_core::navigation_address(address) else {
            continue;
        };
        let title = if title.is_empty() {
            address.clone()
        } else {
            title.to_owned()
        };
        if !found(&words, &title, &address) {
            continue;
        }
        if shown.len() == limit {
            more = true;
            break;
        }
        let link = link_row(
            tk,
            medium,
            ("history-visit", index),
            (title.into(), Some(address.clone().into())),
            None,
            go(cx, address),
        );
        shown.push((day_heading(at, now), link));
    }
    let mut cards = vec![search];
    let mut day: Option<(String, Vec<AnyElement>)> = None;
    for (heading, link) in shown {
        match &mut day {
            Some((current, links)) if *current == heading => links.push(link),
            _ => {
                if let Some((heading, links)) = day.take() {
                    cards.push(
                        group(tk, SharedString::from(heading), "", card(tk, links))
                            .into_any_element(),
                    );
                }
                day = Some((heading, vec![link]));
            }
        }
    }
    match day {
        Some((heading, links)) => cards
            .push(group(tk, SharedString::from(heading), "", card(tk, links)).into_any_element()),
        None => cards.push(
            card(
                tk,
                vec![row(tk, medium, t("No matching pages."), None, Vec::new())],
            )
            .into_any_element(),
        ),
    }
    if more {
        cards.push(show_more(look, cx, "history"));
    }
    cards
}

/// The path of a Settings address, such as `history/clear`.
fn path_of(address: &str) -> String {
    match browser_core::route(address) {
        Some(browser_core::Route::Page(url)) => url.path,
        _ => String::new(),
    }
}

/// The search over the list named `list`, typed in a form of its own that is never sent; it starts
/// as the address's own search (`?q=`). The field, and the words typed, in lower case.
fn filter(
    look: &Look,
    cx: &Context<BrowserWindow>,
    list: &'static str,
    label: &'static str,
) -> (AnyElement, Vec<String>) {
    let id: SharedString = format!("library-filter-{list}").into();
    let asked = look
        .browser
        .settings_address()
        .and_then(|address| match browser_core::route(address) {
            Some(browser_core::Route::Page(url)) => {
                url::form_urlencoded::parse(url.query.as_bytes())
                    .find(|(key, _)| key == "q")
                    .map(|(_, value)| value.into_owned())
            }
            _ => None,
        })
        .unwrap_or_default();
    let typed = look
        .browser
        .settings_fields
        .field(&id, "q")
        .map_or_else(|| asked.clone(), |field| field.read(cx).text().to_string());
    let words = typed.split_whitespace().map(str::to_lowercase).collect();
    let form = SettingsForm {
        id,
        key: "library-filter",
        fixed: Vec::new(),
        fields: vec![("q", asked.into())],
    };
    (
        form_field(look, cx, &form, ("q", label, px(320.))).into_any_element(),
        words,
    )
}

/// Whether a page whose title and address these are has every word typed.
fn found(words: &[String], title: &str, address: &str) -> bool {
    let said = format!("{} {}", title.to_lowercase(), address.to_lowercase());
    words.iter().all(|word| said.contains(word.as_str()))
}

/// How many pages of the list named `list` are shown now.
fn limit(look: &Look, list: &'static str) -> usize {
    let parts = look
        .browser
        .settings_fields
        .pick(SHOWN, list)
        .and_then(|parts| parts.parse::<usize>().ok())
        .unwrap_or(0);
    STEP * (parts + 1)
}

/// Showing as many pages again of the list named `list`.
fn show_more(look: &Look, cx: &Context<BrowserWindow>, list: &'static str) -> AnyElement {
    let next = (limit(look, list) / STEP).to_string();
    let press = cx.listener(move |view, _: &ClickEvent, _, cx| {
        view.pick_settings_value(SHOWN.into(), list, next.clone().into(), cx);
    });
    let more = button(
        look.tk,
        look.medium,
        SharedString::from(format!("{list}-more")),
        t("Show more"),
        press,
    );
    card(
        look.tk,
        vec![row(
            look.tk,
            look.medium,
            SharedString::default(),
            None,
            vec![more.into_any_element()],
        )],
    )
    .into_any_element()
}

/// The sheet open over History, if one is: the question before the history, or the text kept of
/// its pages, goes.
pub(super) fn history_sheet(look: &Look, cx: &Context<BrowserWindow>) -> Option<AnyElement> {
    let open: &str = look.browser.settings_sheet.as_ref()?;
    match open {
        CLEAR => Some(confirm_sheet(
            look,
            cx,
            ("clear-history", "confirm"),
            (
                "Clear history",
                "Remove the browsing history for this profile?",
            ),
        )),
        CLEAR_INDEX => Some(confirm_sheet(
            look,
            cx,
            ("history-text-clear", "confirm"),
            (
                "Clear index",
                "Delete all saved page text for this profile?",
            ),
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{found, path_of};

    #[test]
    fn a_page_is_found_by_every_word_and_clearing_has_its_own_address() {
        let words = vec!["rust".to_owned(), "book".to_owned()];
        assert!(found(
            &words,
            "The Rust Book",
            "https://doc.rust-lang.org/book/"
        ));
        assert!(!found(&words, "Rust", "https://example.com"));
        assert!(found(&[], "Anything", "https://example.com"));
        assert_eq!(path_of("sid://settings/history/clear"), "history/clear");
        assert_eq!(path_of("sid://settings/history?q=rust"), "history");
    }
}
