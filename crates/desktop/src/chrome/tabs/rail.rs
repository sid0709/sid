//! The sidebar of vertical tabs, in the three shapes it takes.
//!
//! *Expanded* is the sidebar as the canvas draws it, on the window's frame from the top of the
//! window: the window's buttons with the tab actions and back, forward and reload in its first row,
//! the address, the favorites as tiles, the space with its tabs, the agent, and the foot with the
//! spaces. The toolbar beside it holds the bookmarks and the buttons. *Collapsed* is a narrow
//! column of icons under a toolbar that runs the width of the window. Resting the pointer on it
//! opens the *flyout*: the expanded sidebar's body over the page, which does not move. All three
//! are the same sidebar, so what they have in common is drawn once, and the sizes that keep every
//! icon where it is as the sidebar widens are shared.

mod body;
mod bottom;
mod collapsed;
mod flyout;
mod popups;
#[cfg(test)]
mod tests;
mod top;

use design_tokens::{Fills, rail};
use gpui::{
    Context, Div, FontWeight, ObjectFit, ScrollHandle, SharedString, Stateful, Window, div,
    prelude::*, px, rgb,
};

use crate::{
    chrome::{
        COLLAPSED_WIDTH, RAIL_PAD, drag_handle, drag_region,
        popup::{self, Popup},
        window_inset,
    },
    icons::{embedded, icon},
    lively::Palette,
    locale::t,
    sidebar::composer::tip,
    toolbar::{self, chrome_button, round_button},
    window::{BrowserWindow, workspace_swipe},
};

use super::{DraggedTab, ICON_INSET, favorite, list, tab_icon};

pub(crate) use collapsed::collapsed;
pub(crate) use flyout::flyout;
pub(crate) use top::address_end;
use top::title_height;

use body::body;
#[cfg(test)]
use popups::panel_top;
use popups::{Hang, popup_in_rail};

/// A tile of the collapsed sidebar: the width left between its two paddings.
const TILE: f32 = COLLAPSED_WIDTH - 2. * RAIL_PAD;
/// The room between the button that widens or narrows the sidebar and the one under it, which the
/// collapsed sidebar and the flyout share.
const STRIP_GAP: f32 = 4.;
/// How tall Tab search is, as a tile and as a row of the flyout.
const STRIP_ROW: f32 = 36.;
/// How tall a tab is, as a tile.
const TAB_ROW: f32 = 36.;
/// The room between a panel and what it hangs from.
const PANEL_GAP: f32 = 4.;
/// How far above the foot of the sidebar a panel sits that opens from the foot.
const FOOT_ROOM: f32 = 52.;
/// How tall the controls at the top of the collapsed sidebar and of the flyout are, with the room
/// around them: the line under them is this far from the top.
const CONTROLS_HEIGHT: f32 = RAIL_PAD + TILE + STRIP_GAP + STRIP_ROW + RAIL_PAD;

/// The expanded sidebar, `width` wide while it slides in or out.
pub(crate) fn vertical(
    browser: &BrowserWindow,
    width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Div {
    let pads = (f32::from(rail::PAD_LEFT), f32::from(rail::PAD_RIGHT));
    let hang = Hang::of(
        browser,
        title_height(),
        address_end() + f32::from(rail::GAP),
    );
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
                .w(rail::WIDTH)
                .h_full()
                .relative()
                .flex()
                .flex_col()
                .pl(rail::PAD_LEFT)
                .pr(rail::PAD_RIGHT)
                .pb(rail::PAD_Y)
                .gap(rail::GAP)
                .child(top::row(browser, window, palette, cx))
                .child(top::address(browser, window, palette, cx))
                .child(body(browser, palette, cx))
                .children(bottom::agent(browser, palette, cx))
                .children(bottom::playing(browser, palette, cx))
                .child(bottom::foot(browser, palette, cx))
                .children(popup_in_rail(browser, hang, pads, palette, cx)),
        )
}

/// The button that widens the collapsed sidebar, in it and in the flyout that opens from it.
fn expand_button(palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    expand_tile(palette).on_click(cx.listener(|view, _, _, cx| view.toggle_rail_collapsed(cx)))
}

fn expand_tile(palette: Palette) -> Stateful<Div> {
    chrome_button("tab-expand", TILE, palette, true).tooltip(tip(t("Expand Tabs"), palette))
}

/// The controls at the top of the collapsed sidebar and of the flyout: the one that widens the
/// sidebar, and under it Tab search. The room around them is the same in both, so each is where
/// it was as the sidebar widens.
fn controls(expand: impl IntoElement, search: impl IntoElement) -> Div {
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(STRIP_GAP))
        .p(px(RAIL_PAD))
        .child(expand)
        .child(search)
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
                .gap(rail::ROW_GAP)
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
        .bg(Fills::of(palette.dark).divider)
}
