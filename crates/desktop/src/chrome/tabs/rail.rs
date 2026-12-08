//! The sidebar of vertical tabs, in the three shapes it takes.
//!
//! *Expanded* is the sidebar beside the toolbar, from the top of the window: the window's
//! buttons and the button that collapses it share its first row, with Tab groups and Tab search
//! at the row's end. *Collapsed* is a narrow column of icons under a toolbar that runs the width
//! of the window. Resting the pointer on it opens the *flyout*: the expanded sidebar's body over
//! the page, which does not move. All three are the same sidebar, so what they have in common is
//! drawn once, and the sizes that keep every icon where it is as the sidebar widens are shared.

mod collapsed;
mod content;
mod flyout;
#[cfg(test)]
mod tests;

use gpui::{
    Context, Div, FontWeight, ObjectFit, ScrollHandle, SharedString, Stateful, Window, div,
    prelude::*, px, rgb,
};

use crate::{
    chrome::{
        COLLAPSED_WIDTH, RAIL_PAD, TABS_WIDTH, drag_handle, drag_region,
        popup::{self, Popup},
        window_inset, workspace_style,
    },
    icons::{embedded, icon},
    lively::Palette,
    locale::t,
    sidebar::composer::tip,
    toolbar::{self, chrome_button, round_button},
    window::{BrowserWindow, workspace_swipe},
};

use super::{DraggedTab, FAVORITE_ROW, ICON_INSET, favorite, list, workspace_badge};

pub(crate) use collapsed::collapsed;
pub(crate) use flyout::flyout;

use content::{body, popup_in_rail};
#[cfg(test)]
use content::{Rows, panel_top};

/// A tile of the collapsed sidebar: the width left between its two paddings.
const TILE: f32 = COLLAPSED_WIDTH - 2. * RAIL_PAD;
/// The room between the button that widens or narrows the sidebar and the pair under it, which
/// the collapsed sidebar and the flyout share.
const STRIP_GAP: f32 = 4.;
/// How far apart the two halves of the pair (Tab groups and Tab search) are: a hairline, so that
/// they read as one control cut in two, as they do in Chrome.
const PAIR_GAP: f32 = 2.;
/// How round the outer corners of the pair are, and the inner ones where its halves meet.
const PAIR_OUTER: f32 = 10.;
const PAIR_INNER: f32 = 4.;
/// How tall Tab groups and Tab search are, as a tile and as a row of the flyout.
const STRIP_ROW: f32 = 34.;
/// How tall a tab is, as a row and as a tile.
const TAB_ROW: f32 = 34.;
/// The room above what the body holds, how tall the row that is first in it is when there is more
/// than one workspace, and the room between a panel and what it hangs from.
const BODY_PAD: f32 = 12.;
const WORKSPACE_ROW: f32 = 34.;
const PANEL_GAP: f32 = 4.;
/// The room between the parts of the body, and between the lines of favorites.
const BODY_GAP: f32 = 14.;
const FAVORITE_GAP: f32 = 8.;
/// How tall the controls at the top of the collapsed sidebar and of the flyout are, with the room
/// around them: the line under them is this far from the top.
const CONTROLS_HEIGHT: f32 = RAIL_PAD + TILE + STRIP_GAP + 2. * STRIP_ROW + PAIR_GAP + RAIL_PAD;

/// The expanded sidebar, `width` wide while it slides in or out.
pub(crate) fn vertical(
    browser: &BrowserWindow,
    width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Div {
    div()
        .w(px(width))
        .h_full()
        .relative()
        .flex_none()
        .overflow_hidden()
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                view.show_context(Popup::TabBar, event.position, window, cx);
            }),
        )
        .child(browser.tab_drag.rects.strip().absolute().size_full())
        .child(workspace_swipe::watch(cx))
        .child(
            div()
                .w(px(TABS_WIDTH))
                .h_full()
                .relative()
                .flex()
                .flex_col()
                .child(header(browser, window, palette, cx))
                .child(divider(palette))
                .child(body(browser, palette, cx))
                .children(popup_in_rail(browser, toolbar::HEIGHT, palette, cx)),
        )
}

/// The first row of the expanded sidebar. The window's buttons are in it, then the button that
/// collapses the sidebar; Tab groups and Tab search are at its end.
fn header(
    browser: &BrowserWindow,
    window: &Window,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    div()
        .h(px(toolbar::HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .child(drag_region(window_inset(window)))
        .child(
            chrome_button("tab-collapse", 34., palette, true)
                .tooltip(tip(t("Collapse Tabs"), palette))
                .on_click(cx.listener(|view, _, _, cx| view.toggle_rail_collapsed(cx))),
        )
        .when(browser.kind.is_private(), |row| {
            row.child(crate::chrome::private_badge(browser.kind, palette))
        })
        .child(drag_handle().h_full().flex_1())
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(PAIR_GAP))
                .mr(px(RAIL_PAD))
                .child(
                    half(
                        strip_button("strip-groups", "tab-groups", "Tab groups", palette),
                        Along::Row,
                        false,
                    )
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.toggle_popup(Popup::TabGroups, window, cx)
                    })),
                )
                .child(
                    half(
                        strip_button("strip-search", "tab-search", "Search tabs", palette),
                        Along::Row,
                        true,
                    )
                    .on_click(
                        cx.listener(|view, _, window, cx| view.toggle_tab_search(window, cx)),
                    ),
                ),
        )
}

/// A square button of the header, still to be rounded as the half of a pair that it is.
fn strip_button(
    id: &'static str,
    glyph: &'static str,
    help: &'static str,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(32.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgb(palette.surface))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
        .child(icon(glyph, 16., palette.ink))
        .tooltip(tip(t(help), palette))
}

/// The button that widens the collapsed sidebar, in it and in the flyout that opens from it.
fn expand_button(palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    expand_tile(palette).on_click(cx.listener(|view, _, _, cx| view.toggle_rail_collapsed(cx)))
}

fn expand_tile(palette: Palette) -> Stateful<Div> {
    chrome_button("tab-expand", TILE, palette, true).tooltip(tip(t("Expand Tabs"), palette))
}

/// The controls at the top of the collapsed sidebar and of the flyout: the one that widens the
/// sidebar, and under it Tab groups and Tab search as one pair. The room around them is the same
/// in both, so each is where it was as the sidebar widens.
fn controls(expand: impl IntoElement, groups: impl IntoElement, search: impl IntoElement) -> Div {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(STRIP_GAP))
        .px(px(RAIL_PAD))
        .pt(px(RAIL_PAD))
        .pb(px(RAIL_PAD))
        .child(expand)
        .child(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(PAIR_GAP))
                .child(groups)
                .child(search),
        )
}

/// Which way the two halves of Tab groups and Tab search lie.
#[derive(Clone, Copy)]
enum Along {
    /// Side by side: the first row of the expanded sidebar.
    Row,
    /// One under the other: the collapsed sidebar and the flyout.
    Column,
}

/// Rounds a button as one half of the pair: round on the outside, and nearly square where it meets
/// the other half, so that the two read as one control cut in two.
fn half<E: Styled>(button: E, along: Along, second: bool) -> E {
    let (round, flat) = (px(PAIR_OUTER), px(PAIR_INNER));
    let (top_left, top_right, bottom_left, bottom_right) = match (along, second) {
        (Along::Row, false) => (round, flat, round, flat),
        (Along::Row, true) => (flat, round, flat, round),
        (Along::Column, false) => (round, round, flat, flat),
        (Along::Column, true) => (flat, flat, round, round),
    };
    button
        .rounded_tl(top_left)
        .rounded_tr(top_right)
        .rounded_bl(bottom_left)
        .rounded_br(bottom_right)
}

/// A list that scrolls, and a button after its last row. While the rows are shorter than the room
/// the button follows them; when they fill it the list scrolls and the button stays in view. The
/// list scrolls by `scroll`, which a tab dragged to its ends scrolls too.
fn list_then_button<E: IntoElement>(
    id: &'static str,
    rows: impl IntoIterator<Item = E>,
    button: impl IntoElement,
    scroll: &ScrollHandle,
) -> Div {
    div()
        .relative()
        .flex_initial()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .id(id)
                .flex_initial()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(scroll)
                .flex()
                .flex_col()
                .gap(px(2.))
                .children(rows),
        )
        .child(button)
}

/// The tabs above and the footer below, which stays at the foot of the sidebar however few tabs
/// there are, and does not leave it when there are many.
fn list_over_footer(list: impl IntoElement, footer: impl IntoElement) -> Div {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .justify_between()
        .child(list)
        // The room between them is a place to take the window by.
        .child(drag_handle().flex_1().min_h_0())
        .child(footer)
}

/// The line between the controls at the top and the tabs.
fn divider(palette: Palette) -> Div {
    div()
        .h(px(1.))
        .mx(px(RAIL_PAD))
        .flex_none()
        .bg(rgb(palette.outline))
}
