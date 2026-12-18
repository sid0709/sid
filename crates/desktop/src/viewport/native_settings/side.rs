//! The column on the left of Settings: the title, the search, and the list of sections. What is
//! typed in the search narrows the list to the sections whose names and words have all of it, as
//! the page's search finds them.

use design_tokens::{Tokens, nav, text};
use gpui::{Context, Focusable as _, FontWeight, Window, div, prelude::*, px};

use super::{Section, parts};
use crate::{
    locale::t,
    pages::settings_shared::{Entry, GROUPS},
    window::BrowserWindow,
};

pub(super) fn render(
    browser: &BrowserWindow,
    section: Option<Section>,
    tk: Tokens,
    medium: FontWeight,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let search = browser.settings_search.read(cx);
    let query = search.text().trim().to_owned();
    let focused = search.focus_handle(cx).is_focused(window);
    let mut list = div()
        .id("native-settings-sections")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .px(nav::PAD_X)
        .pb(nav::PAD_BOTTOM)
        .flex()
        .flex_col()
        .gap(nav::GAP);
    let mut index: usize = 0;
    for (number, (group, entries)) in matching(&query).into_iter().enumerate() {
        list = list.child(parts::group_label(tk, t(group), number == 0));
        for entry in entries {
            let address = entry.href();
            // While a search is typed, the list is what it found: no section in it is the one shown.
            let chosen = query.is_empty() && Some(entry.id) == section.map(Section::id);
            list = list.child(parts::nav_item(
                tk,
                medium,
                ("native-settings-section", index),
                (entry.icon, t(entry.title)),
                chosen,
                cx.listener(move |view, _, window, cx| {
                    view.open_settings_section(&address, window, cx);
                }),
            ));
            index += 1;
        }
    }
    div()
        .relative()
        .w(nav::WIDTH)
        .h_full()
        .flex_none()
        .flex()
        .flex_col()
        .child(
            div()
                .flex_none()
                .px(nav::PAD_X)
                .pt(nav::PAD_TOP)
                .pb(nav::SEARCH_BOTTOM)
                .flex()
                .flex_col()
                .child(
                    div()
                        .px(nav::TITLE_PAD_X)
                        .pb(nav::TITLE_PAD_BOTTOM)
                        .text_size(text::DISPLAY.size)
                        .line_height(text::DISPLAY.line_height)
                        .font_weight(text::SEMIBOLD)
                        .child(t("Settings")),
                )
                .child(
                    div()
                        .id("native-settings-search")
                        .on_click(cx.listener(|view, _, window, cx| {
                            window.focus(&view.settings_search.read(cx).focus_handle(cx));
                            cx.notify();
                        }))
                        .child(parts::search_field(
                            tk,
                            browser.settings_search.clone(),
                            focused,
                        )),
                ),
        )
        .child(list)
        // The column's edge: a hairline over its right side, which takes no room, as the canvas's
        // inset shadow.
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .w(px(1.))
                .bg(tk.hairline),
        )
}

/// The groups of sections with the sections in them whose names and words have every word of
/// `query`: all of them when nothing is typed.
pub(super) fn matching(query: &str) -> Vec<(&'static str, Vec<&'static Entry>)> {
    let words = words(query);
    GROUPS
        .iter()
        .filter_map(|(group, entries)| {
            let found: Vec<&'static Entry> = entries
                .iter()
                .filter(|entry| has_all(&said_of_entry(entry), &words))
                .collect();
            (!found.is_empty()).then_some((*group, found))
        })
        .collect()
}

/// What a section is found by: its name as it is shown and as it is written, and its words, in
/// the language of the screens too.
pub(super) fn said_of_entry(entry: &Entry) -> String {
    let terms = crate::locale::search_terms(entry.id).unwrap_or_default();
    format!("{} {} {} {terms}", t(entry.title), entry.title, entry.terms)
}

/// The section Return in the search goes to: the first whose name has what is typed, else the
/// first found; none with nothing typed.
pub(crate) fn first_match(query: &str) -> Option<String> {
    let words = words(query);
    if words.is_empty() {
        return None;
    }
    let found: Vec<&'static Entry> = matching(query)
        .into_iter()
        .flat_map(|(_, found)| found)
        .collect();
    let named = found
        .iter()
        .find(|entry| has_all(&format!("{} {}", t(entry.title), entry.title), &words));
    named.or(found.first()).map(|entry| entry.href())
}

fn words(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

fn has_all(text: &str, words: &[String]) -> bool {
    let text = text.to_lowercase();
    words.iter().all(|word| text.contains(word.as_str()))
}
