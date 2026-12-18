//! The search over every row of Settings: what is typed finds the rows that have all its words,
//! in the sections of the list, and a section by its name and words when none of its rows has
//! them. The rows are those the sections draw, so a row exists here as soon as it exists in its
//! section; a result leads to its section with the row lit (`?find=`, `seen.rs`).

use design_tokens::Tokens;
use gpui::{AnyElement, Context, FontWeight, SharedString, prelude::*};

use super::{
    Look, Section,
    parts::{card, group, link_row},
    sections,
    seen::{Said, collecting},
    side::said_of_entry,
    wire::go,
};
use crate::{
    locale::{phrase, t},
    pages::settings_shared::{Entry, GROUPS},
    window::BrowserWindow,
};

/// How many of a section's own rows are shown when the section was found by its name.
const NAMED_ROWS: usize = 2;

/// The words of what is typed, in lower case.
pub(super) fn words(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

/// What each section of the list says in its rows, as they stand now: drawn, and not shown.
pub(super) fn index(look: &Look, cx: &Context<BrowserWindow>) -> Vec<(&'static Entry, Vec<Said>)> {
    let look = &look.plain_address();
    look.browser.with_settings(|snap| {
        GROUPS
            .iter()
            .flat_map(|(_, entries)| entries.iter())
            .map(|entry| {
                let rows = Section::of(&entry.href())
                    .map(|section| collecting(|| sections::body(section, snap, look, cx)).1)
                    .unwrap_or_default();
                (entry, rows)
            })
            .collect()
    })
}

/// A section the search found: the rows of it that have the words, or, when none does, the
/// first of its rows, found by the section's name.
pub(super) struct Hit {
    pub entry: &'static Entry,
    pub rows: Vec<Said>,
    pub by_name: bool,
}

/// The sections with rows that have every word, in the list's order, and those with none that
/// have them in their name and words.
pub(super) fn hits(index: &[(&'static Entry, Vec<Said>)], words: &[String]) -> Vec<Hit> {
    if words.is_empty() {
        return Vec::new();
    }
    index
        .iter()
        .filter_map(|(entry, rows)| {
            let found: Vec<Said> = rows
                .iter()
                .filter(|said| said.has_all(words))
                .cloned()
                .collect();
            if !found.is_empty() {
                return Some(Hit {
                    entry,
                    rows: found,
                    by_name: false,
                });
            }
            let said = said_of_entry(entry).to_lowercase();
            words
                .iter()
                .all(|word| said.contains(word.as_str()))
                .then(|| Hit {
                    entry,
                    rows: rows.iter().take(NAMED_ROWS).cloned().collect(),
                    by_name: true,
                })
        })
        .collect()
}

/// The address that leads to a section, with a row of it to light when one was found.
pub(super) fn address(entry: &Entry, found: Option<&Said>) -> String {
    match found {
        Some(said) => format!(
            "{}?find={}",
            entry.href(),
            url::form_urlencoded::byte_serialize(said.label.as_bytes()).collect::<String>()
        ),
        None => entry.href(),
    }
}

/// The words of the row a search led to, from the address of the section.
pub(super) fn found_words(address: &str) -> Vec<String> {
    let Some(browser_core::Route::Page(url)) = browser_core::route(address) else {
        return Vec::new();
    };
    url::form_urlencoded::parse(url.query.as_bytes())
        .find(|(key, _)| key == "find")
        .map(|(_, value)| words(&value))
        .unwrap_or_default()
}

/// What Return in the search goes to: the first thing found.
pub(crate) fn first_found(
    browser: &BrowserWindow,
    window: &gpui::Window,
    cx: &Context<BrowserWindow>,
    query: &str,
) -> Option<String> {
    let words = words(query);
    if words.is_empty() {
        return None;
    }
    let look = Look::of(browser, window, cx);
    let hits = hits(&index(&look, cx), &words);
    let first = hits.first()?;
    Some(match first.by_name {
        true => first.entry.href(),
        false => address(first.entry, first.rows.first()),
    })
}

/// The heading over the results, and the results: each section found, with its rows.
pub(super) fn results(
    tk: Tokens,
    medium: FontWeight,
    look: &Look,
    cx: &Context<BrowserWindow>,
    query: &str,
) -> (String, Vec<AnyElement>) {
    let query = query.trim();
    let hits = hits(&index(look, cx), &words(query));
    let heading = match hits.len() {
        0 => phrase("No settings match “{}”.", &[&query]),
        1 => phrase("1 section matches “{}”", &[&query]),
        count => phrase("{} sections match “{}”", &[&count, &query]),
    };
    if hits.is_empty() {
        let said = t("Try another word, or look through the sections on the left.");
        let row = super::parts::row(tk, medium, SharedString::from(said), None, Vec::new());
        return (heading, vec![card(tk, vec![row]).into_any_element()]);
    }
    let mut shown = 0_usize;
    let mut groups = Vec::new();
    for hit in &hits {
        let mut rows = Vec::new();
        let mut next = |rows: &mut Vec<AnyElement>,
                        words: (SharedString, Option<SharedString>),
                        to: String| {
            shown += 1;
            rows.push(link_row(
                tk,
                medium,
                ("found", shown),
                words,
                None,
                go(cx, to),
            ));
        };
        if hit.by_name {
            let go_to = phrase("Go to {}", &[&t(hit.entry.title)]);
            next(&mut rows, (go_to.into(), None), hit.entry.href());
        }
        for said in &hit.rows {
            let to = if hit.by_name {
                address(hit.entry, None)
            } else {
                address(hit.entry, Some(said))
            };
            next(&mut rows, (said.label.clone(), said.detail.clone()), to);
        }
        groups.push(group(tk, t(hit.entry.title), "", card(tk, rows)).into_any_element());
    }
    (heading, groups)
}

#[cfg(test)]
mod tests {
    use super::{Hit, address, found_words, hits, words};
    use crate::{pages::settings_shared::GROUPS, viewport::native_settings::seen::Said};

    fn said(label: &str, detail: Option<&str>) -> Said {
        Said {
            label: label.to_owned().into(),
            detail: detail.map(|detail| detail.to_owned().into()),
        }
    }

    fn entry(id: &str) -> &'static crate::pages::settings_shared::Entry {
        GROUPS
            .iter()
            .flat_map(|(_, entries)| entries.iter())
            .find(|entry| entry.id == id)
            .expect("an entry of the list")
    }

    fn ids(found: &[Hit]) -> Vec<&'static str> {
        found.iter().map(|hit| hit.entry.id).collect()
    }

    #[test]
    fn a_row_is_found_by_all_the_words_of_what_it_says() {
        let index = vec![
            (
                entry("appearance"),
                vec![
                    said("Font size", Some("How large text is.")),
                    said("Theme", None),
                    said("Page zoom", Some("Make text larger.")),
                ],
            ),
            (
                entry("downloads"),
                vec![said("Ask where to save each file", None)],
            ),
        ];
        let found = hits(&index, &words("Text LARGE"));
        assert_eq!(ids(&found), ["appearance"]);
        let labels: Vec<&str> = found[0].rows.iter().map(|row| row.label.as_ref()).collect();
        assert_eq!(labels, ["Font size", "Page zoom"]);
        assert!(!found[0].by_name);
        assert!(hits(&index, &words("   ")).is_empty());
        assert!(hits(&index, &words("zzzz")).is_empty());
    }

    #[test]
    fn a_section_with_no_such_row_is_found_by_its_name_and_words_with_its_first_rows() {
        let index = vec![(
            entry("downloads"),
            vec![said("One", None), said("Two", None), said("Three", None)],
        )];
        let found = hits(&index, &words("downloads"));
        assert_eq!(ids(&found), ["downloads"]);
        assert!(found[0].by_name);
        assert_eq!(found[0].rows.len(), 2);
    }

    #[test]
    fn a_result_leads_to_its_section_with_the_row_to_light() {
        let downloads = entry("downloads");
        assert_eq!(address(downloads, None), "sid://settings/downloads");
        let row = said("Ask where to save each file", None);
        let to = address(downloads, Some(&row));
        assert_eq!(
            to,
            "sid://settings/downloads?find=Ask+where+to+save+each+file"
        );
        // The section opened by it knows what to light.
        assert_eq!(
            found_words(&to),
            ["ask", "where", "to", "save", "each", "file"]
        );
        assert!(found_words("sid://settings/downloads").is_empty());
        assert!(found_words("https://example.com/?find=x").is_empty());
    }
}
