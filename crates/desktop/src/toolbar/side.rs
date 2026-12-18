//! The toolbar beside the expanded sidebar of vertical tabs, as the canvas draws it: the bookmarks
//! at its start and the buttons at its end, a little under the top of the window. Back, forward,
//! reload and the address are in the sidebar, and so is the agent.

use design_tokens::{Fills, toolbar as bar};
use gpui::{Context, Div, MouseButton, MouseDownEvent, Stateful, Window, div, prelude::*, px};

use crate::{
    chrome::{self, BarLayout, bookmarks, popup::Popup},
    lively::Palette,
    window::BrowserWindow,
};

use super::{proxy, trailing};

/// The widest a window is for the button of all the bookmarks to name itself.
const LABEL_FROM: f32 = 1180.;

pub(super) fn render(
    browser: &BrowserWindow,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let layout = BarLayout::Side;
    let bookmarked = bookmarks::shown(browser);
    let labelled = f32::from(window.viewport_size().width) > LABEL_FROM;
    let chip = proxy::chip(browser, palette, window, cx);
    div()
        .id("page-bar")
        .w_full()
        .h(bar::SIDE_HEIGHT)
        .mt(bar::SIDE_TOP)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(4.))
        .pl(px(2.))
        .pr(px(layout.inset()))
        .child(
            // The bookmarks, and what is left of the room before the buttons: a place to take the
            // window by, as a title bar is.
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|view, event: &MouseDownEvent, window, cx| {
                        view.show_context(Popup::BookmarkBar, event.position, window, cx);
                    }),
                )
                .when(bookmarked, |row| {
                    row.child(bookmarks::chips(browser, palette, cx))
                })
                .child(chrome::drag_handle().h_full().flex_1().min_w(px(12.))),
        )
        .when(bookmarked, |row| {
            row.child(bookmarks::all_button(labelled, false, palette, cx))
        })
        .children(chip.map(|chip| chip.element))
        .when(bookmarked, |row| row.child(divider(palette)))
        .child(trailing::render(browser, false, layout, palette, cx))
}

/// The line between the bookmarks' button and the buttons of the row.
fn divider(palette: Palette) -> Div {
    div()
        .flex_none()
        .mx(px(4.))
        .w(px(1.))
        .h(bar::DIVIDER_HEIGHT)
        .bg(Fills::of(palette.dark).divider_toolbar)
}
