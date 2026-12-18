//! The two lists under the search of tabs: the tabs that are open and the ones that were closed,
//! each in a part that folds, and what a row of them says.

use browser_core::{ClosedEntry, NEW_TAB, Tab};
use design_tokens::Tokens;
use gpui::{
    AnyElement, Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rgb,
};

use crate::{
    chrome::popup::{
        Popup,
        look::{self, actionable},
    },
    icons::{icon, site_icon},
    lively::{self, Palette},
    locale::{phrase, t},
    window::{BrowserWindow, extensions::access::host_of},
};

/// Bits of `BrowserWindow::tab_search_folded`.
const OPEN_FOLDED: u8 = 1;
const CLOSED_FOLDED: u8 = 2;
/// The most rows each part lists.
const MOST_OPEN: usize = 40;
const MOST_CLOSED: usize = 10;

/// The head of a part of the list: its name, how many there are in it, and the chevron that folds
/// it, which points up while it is open.
fn part_head(
    id: &'static str,
    title: &'static str,
    count: usize,
    folded: bool,
    bit: u8,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    actionable(
        div()
            .id(id)
            .h(px(40.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .rounded(px(10.))
            .text_size(px(14.))
            .line_height(px(20.))
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(t(title)),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .text_color(rgb(palette.subtle))
                    .child(count.to_string()),
            )
            .child(icon(
                if folded {
                    "menu-chevron-down"
                } else {
                    "menu-chevron-up"
                },
                14.,
                palette.ink,
            )),
        palette,
    )
    .on_click(cx.listener(move |view, _, _, cx| {
        view.tab_search_folded
            .set(view.tab_search_folded.get() ^ bit);
        cx.notify();
    }))
}

/// What a part says when it has nothing to list.
fn nothing(text: &'static str, palette: Palette) -> Div {
    div()
        .px(px(12.))
        .pt(px(6.))
        .pb(px(10.))
        .text_size(px(13.))
        .line_height(px(19.))
        .text_color(rgb(palette.muted))
        .child(t(text))
}

/// The open tabs of every space that match what is typed.
pub(super) fn open_part(
    browser: &BrowserWindow,
    query: &str,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tabs: Vec<&Tab> = browser
        .tabs
        .iter()
        .filter(|tab| matches(tab.label(), &tab.address, query))
        .collect();
    let folded = browser.tab_search_folded.get() & OPEN_FOLDED != 0;
    let current = browser.tabs.active().map(|tab| tab.id);
    let spaces: Vec<&str> = browser.workspace_names().collect();
    let in_front: Vec<_> = browser.tabs.visible().map(|tab| tab.id).collect();
    div()
        .flex_none()
        .flex()
        .flex_col()
        .child(part_head(
            "tab-search-open",
            "Open tabs",
            tabs.len(),
            folded,
            OPEN_FOLDED,
            palette,
            cx,
        ))
        .when(!folded, |part| {
            part.children(tabs.iter().take(MOST_OPEN).map(|tab| {
                let id = tab.id;
                let on_it = Some(id) == current;
                // Only the tabs of the space in front can be closed from here, and not the pinned.
                let closable = !tab.pinned && in_front.contains(&id);
                list_row(
                    ("search-tab", id.value() as usize),
                    tab_glyph(browser, tab, palette),
                    tab.label().to_owned(),
                    meta(&tab.address, spaces.get(tab.workspace).copied()),
                    on_it,
                    closable.then(|| {
                        cx.listener(move |view, _, window, cx| {
                            // The tab goes and the search stays, as the canvas's does.
                            view.close(id, window, cx);
                            view.popup = Some(Popup::TabSearch);
                            cx.notify();
                        })
                    }),
                    palette,
                    cx.listener(move |view, _, window, cx| {
                        view.activate_search_result(id, window, cx)
                    }),
                )
            }))
            .when(tabs.is_empty(), |part| {
                part.child(nothing(
                    if query.is_empty() {
                        "No tabs open."
                    } else {
                        "No open tabs match."
                    },
                    palette,
                ))
            })
        })
}

/// The tabs and groups that were closed, newest first, that match what is typed.
pub(super) fn closed_part(
    browser: &BrowserWindow,
    query: &str,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let closed: Vec<(usize, &ClosedEntry)> = browser
        .tabs
        .recently_closed()
        .iter()
        .enumerate()
        .rev()
        .filter(|(_, entry)| match entry {
            ClosedEntry::Tab(tab) => matches(tab.label(), &tab.address, query),
            ClosedEntry::Group { title, .. } => matches(title, "", query),
        })
        .collect();
    let folded = browser.tab_search_folded.get() & CLOSED_FOLDED != 0;
    div()
        .flex_none()
        .flex()
        .flex_col()
        .child(part_head(
            "tab-search-closed",
            "Recently closed",
            closed.len(),
            folded,
            CLOSED_FOLDED,
            palette,
            cx,
        ))
        .when(!folded, |part| {
            part.children(closed.iter().take(MOST_CLOSED).map(|(index, entry)| {
                let index = *index;
                let (glyph, meta) = match entry {
                    ClosedEntry::Tab(tab) => (
                        site_icon(&tab.address, 18., palette.icon, palette.dark),
                        meta(&tab.address, None),
                    ),
                    ClosedEntry::Group { tabs, .. } => (
                        icon("menu-collections", 18., palette.icon).into_any_element(),
                        phrase("{} tabs", &[&tabs.len()]),
                    ),
                };
                list_row(
                    ("search-closed", index),
                    glyph,
                    entry.label().to_owned(),
                    meta,
                    false,
                    None::<fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App)>,
                    palette,
                    cx.listener(move |view, _, window, cx| view.reopen_closed(index, window, cx)),
                )
            }))
            .when(closed.is_empty(), |part| {
                part.child(nothing(
                    if query.is_empty() {
                        "Nothing closed yet."
                    } else {
                        "Nothing closed matches."
                    },
                    palette,
                ))
            })
        })
}

/// A row of the list: the tab's icon on a tile, its title and where it is, a mark on the one the
/// window is on, and a button to close it where it can be.
#[allow(clippy::too_many_arguments)]
fn list_row<C, F>(
    id: (&'static str, usize),
    glyph: AnyElement,
    title: String,
    meta: String,
    current: bool,
    close: Option<C>,
    palette: Palette,
    open: F,
) -> Div
where
    C: Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    F: Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
{
    let tokens = Tokens::of(palette.dark);
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(2.))
        .rounded(px(12.))
        .when(current, |row| row.bg(look::current_fill(palette.dark)))
        .child(
            actionable(
                div()
                    .id(id)
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .px(px(8.))
                    .py(px(6.))
                    .rounded(px(12.))
                    .text_size(px(14.))
                    .line_height(px(20.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(38.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(11.))
                            .bg(tokens.tile)
                            .child(glyph),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(lively::MEDIUM)
                                    .child(SharedString::from(title)),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .text_color(rgb(palette.muted))
                                    .child(SharedString::from(meta)),
                            ),
                    )
                    .when(current, |main| {
                        main.child(
                            div()
                                .flex_none()
                                .h(px(20.))
                                .px(px(8.))
                                .flex()
                                .items_center()
                                .rounded_full()
                                .bg(tokens.fill_track)
                                .text_size(px(11.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(t("Current")),
                        )
                    }),
                palette,
            )
            .on_click(open),
        )
        .when_some(close, |row, close| {
            row.child(
                actionable(
                    div()
                        .id((id.0, id.1 + 1_000_000))
                        .flex_none()
                        .size(px(30.))
                        .mr(px(4.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(9.))
                        .child(icon("menu-close", 13., palette.icon)),
                    palette,
                )
                .on_click(close),
            )
        })
}

/// Whether a tab with this title and address is one the search is for: what is typed (in lower
/// case) is in either.
fn matches(title: &str, address: &str, query: &str) -> bool {
    query.is_empty()
        || title.to_lowercase().contains(query)
        || address.to_lowercase().contains(query)
}

/// What is said under a tab's title: its site, and the space it is in.
fn meta(address: &str, space: Option<&str>) -> String {
    let site = if address == NEW_TAB {
        t("Start page").to_owned()
    } else {
        host_of(address)
            .map(|host| host.trim_start_matches("www.").to_owned())
            .unwrap_or_else(|| address.to_owned())
    };
    match space {
        Some(space) => format!("{site} · {space}"),
        None => site,
    }
}

/// What stands for the tab on its tile: the icon its site gave it, or the Start Page's own.
fn tab_glyph(browser: &BrowserWindow, tab: &Tab, palette: Palette) -> AnyElement {
    if tab.address == NEW_TAB {
        return icon("menu-home", 18., palette.icon).into_any_element();
    }
    match browser.favicon(tab) {
        Some(image) => gpui::img(image)
            .size(px(18.))
            .flex_none()
            .rounded(px(5.))
            .into_any_element(),
        None => site_icon(&tab.address, 18., palette.icon, palette.dark),
    }
}

#[cfg(test)]
mod tests {
    use super::{matches, meta};

    #[test]
    fn a_tab_matches_by_its_title_or_its_address_in_any_case() {
        assert!(matches("Mail", "https://example.com/inbox", ""));
        assert!(matches("Mail", "https://example.com/inbox", "mail"));
        assert!(matches("Mail", "https://example.com/inbox", "example"));
        assert!(!matches("Mail", "https://example.com/inbox", "calendar"));
    }

    #[test]
    fn a_tab_is_told_by_its_site_and_its_space() {
        assert_eq!(
            meta("https://www.example.com/inbox", Some("Studio")),
            "example.com · Studio"
        );
        assert_eq!(meta("https://example.com/", None), "example.com");
    }
}
