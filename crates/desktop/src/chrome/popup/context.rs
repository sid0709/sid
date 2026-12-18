//! The search of tabs, as the canvas draws its tab actions: three things to do with the tabs, a
//! field that narrows what is listed as you type, and the open tabs and the closed ones under it,
//! each in a part that folds.

use design_tokens::Tokens;
use gpui::{Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rgb};

use super::look::{self, actionable};
use crate::{
    icons::icon,
    lively::{self, Palette},
    locale::{phrase, t},
    window::BrowserWindow,
};

mod list;
use list::{closed_part, open_part};

/// The search of tabs, `room` high at the most; its list scrolls under the rest.
pub(super) fn tab_search(
    browser: &BrowserWindow,
    room: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let typed = browser.popup_input.read(cx).text().to_owned();
    let query = typed.trim().to_lowercase();
    div()
        .max_h(px(room))
        .flex()
        .flex_col()
        .overflow_hidden()
        .text_color(rgb(palette.ink))
        .child(actions(browser, palette, cx))
        .child(
            div()
                .flex_none()
                .mx(px(16.))
                .h(px(1.))
                .bg(Tokens::of(palette.dark).hairline_card),
        )
        .child(search_block(browser, !typed.is_empty(), palette, cx))
        .child(
            div()
                .id("search-tab-results")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .px(px(8.))
                .pt(px(2.))
                .pb(px(10.))
                .child(open_part(browser, &query, palette, cx))
                .child(closed_part(browser, &query, palette, cx)),
        )
}

/// A thing to do with the tabs: its icon, what it does, and a hint at the end.
fn action_row(
    id: &'static str,
    glyph: &'static str,
    label: SharedString,
    hint: Option<SharedString>,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(40.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(12.))
        .rounded(px(10.))
        .text_size(px(14.))
        .line_height(px(20.))
        .font_weight(lively::MEDIUM)
        .child(
            div()
                .flex_none()
                .w(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .child(icon(glyph, 16., palette.ink)),
        )
        .child(div().flex_1().min_w_0().truncate().child(label))
        .when_some(hint, |row, hint| {
            row.child(
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(rgb(palette.subtle))
                    .child(hint),
            )
        })
}

/// What can be done with the tabs as a whole: how they are laid out, to put the day's in order,
/// and to look after the spaces.
fn actions(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let horizontal = browser.profile.horizontal_tabs;
    let spaces = browser.workspace_names().count();
    let sortable = browser
        .tabs
        .visible()
        .filter(|tab| !tab.pinned && tab.group.is_none())
        .count()
        > 1;
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(px(8.))
        .pt(px(8.))
        .pb(px(6.))
        .child(
            actionable(
                action_row(
                    "tab-layout",
                    "menu-layout",
                    t(if horizontal {
                        "Turn on vertical tabs"
                    } else {
                        "Turn off vertical tabs"
                    })
                    .into(),
                    None,
                    palette,
                ),
                palette,
            )
            .on_click(cx.listener(move |view, _, window, cx| {
                view.profile.horizontal_tabs = !horizontal;
                view.profile.hide_tabs = false;
                view.save_profile();
                view.close_popup(window, cx);
            })),
        )
        .when(browser.uses_ai(), |rows| {
            let row = action_row(
                "tidy-tabs",
                "menu-organize",
                t("Organize tabs").into(),
                sortable.then(|| t("Groups today’s tabs by topic").into()),
                palette,
            );
            rows.child(if sortable {
                actionable(row, palette).on_click(cx.listener(|view, _, window, cx| {
                    view.close_popup(window, cx);
                    view.group_tabs_with_ai(window, cx);
                }))
            } else {
                row.opacity(0.48)
            })
        })
        .child(
            actionable(
                action_row(
                    "manage-spaces",
                    "menu-spaces",
                    t("Manage spaces").into(),
                    Some(phrase("{} spaces", &[&spaces]).into()),
                    palette,
                ),
                palette,
            )
            .on_click(cx.listener(|view, _, window, cx| {
                view.toggle_popup(super::Popup::Workspaces, window, cx)
            })),
        )
}

/// The field that narrows the tabs: on the second ground, a ring that is the ink's while
/// something is typed, a magnifier, the text, and at the end the keys that open this search, or
/// the button that clears what is typed.
fn search_block(
    browser: &BrowserWindow,
    typed: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tokens = Tokens::of(palette.dark);
    div().flex_none().px(px(12.)).pt(px(12.)).pb(px(6.)).child(
        div()
            .h(px(42.))
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .rounded(px(12.))
            .bg(tokens.panel)
            .border(px(1.5))
            .border_color(if typed {
                tokens.ink
            } else {
                look::field_ring(palette.dark)
            })
            .text_size(px(15.))
            .line_height(px(20.))
            .child(icon("menu-find", 17., palette.ink))
            .child(div().flex_1().min_w_0().child(browser.popup_input.clone()))
            .child(if typed {
                look::actionable(
                    div()
                        .id("clear-tab-search")
                        .flex_none()
                        .size(px(26.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(8.))
                        .child(icon("menu-close", 12., palette.icon)),
                    palette,
                )
                .on_click(cx.listener(|view, _, window, cx| view.clear_popup_input(window, cx)))
                .into_any_element()
            } else {
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(lively::MEDIUM)
                    .text_color(rgb(palette.subtle))
                    .child(look::keys("⇧⌘A", "Ctrl+Shift+A"))
                    .into_any_element()
            }),
    )
}
