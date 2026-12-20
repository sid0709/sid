//! The menus and panels the window draws over the page where they were opened: the context menus
//! of the tabs, the search of tabs, and the panels that hang from a button of the sidebar.

use gpui::{AnyElement, Context, Corner, Window, anchored, div, point, prelude::*, px};

use crate::{chrome::popup, window::BrowserWindow};

pub(in crate::window) fn page_overlay(
    browser: &BrowserWindow,
    popup: popup::Popup,
    width: f32,
    height: f32,
    palette: crate::lively::Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    // The search of tabs hangs from the button that opens it, 384 wide and as tall as the canvas
    // gives it; the other panels are 280 wide.
    let tabs = popup == popup::Popup::TabSearch;
    let menu_width = if tabs {
        (width - 16.).clamp(1., design_tokens::popup::WIDE_WIDTH)
    } else if popup.drawn_by_window() {
        // The context menus of the tabs are 240 wide, as the canvas draws them.
        (width - 16.).clamp(1., design_tokens::popup::MENU_WIDTH)
    } else {
        (width - 16.).clamp(1., 280.)
    };
    let (x, y) = browser
        .popup_anchor
        .map_or((width - menu_width - 8., 94.), |point| {
            (point.x.to_f64() as f32, point.y.to_f64() as f32)
        });
    let left = x.clamp(8., (width - menu_width - 8.).max(8.));
    let card = |room: f32| {
        popup::look::lifted_over_page(
            popup,
            palette,
            Some(room),
            [
                browser
                    .viewport
                    .capture_overlay(popup::corner(popup) as i32)
                    .into_any_element(),
                popup::panel(browser, popup, palette, Some(window), cx).into_any_element(),
            ],
        )
    };
    if popup.at_pointer() {
        // A menu opened where something was pressed stands there, and the window moves it in as
        // far as it must to show all of it: one that stood from the pointer to the window's edge
        // would be cut off by it. A menu taller than the window scrolls.
        return anchored()
            .position(point(px(left), px(y)))
            .anchor(Corner::TopLeft)
            .snap_to_window_with_margin(px(8.))
            .child(
                div()
                    .id("page-menu-overlay")
                    .w(px(menu_width))
                    .child(card((height - 16.).max(30.))),
            )
            .into_any_element();
    }
    let top = if tabs { y } else { y + 24. };
    let top = top.clamp(4., (height - 300.).max(4.));
    let room = (height - top - 8.).max(30.);
    let room = if tabs {
        room.min(design_tokens::popup::TABS_MAX_HEIGHT)
    } else {
        room
    };
    div()
        .id("page-menu-overlay")
        .absolute()
        .top(px(top))
        .left(px(left))
        .w(px(menu_width))
        .child(card(room))
        .into_any_element()
}
