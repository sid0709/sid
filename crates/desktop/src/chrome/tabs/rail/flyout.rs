//! The flyout: the collapsed sidebar opened over the page while the pointer rests on it.
//!
//! It is the collapsed sidebar widened in place. The controls at its top are the tiles of the
//! collapsed sidebar with their names beside them, in the same places, and what is under them is
//! the expanded sidebar's body. It floats over the page, which keeps its place, so the page is cut
//! open where it is drawn.

use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use crate::{
    chrome::{self, GUTTER, TABS_WIDTH, popup::Popup},
    icons::icon,
    lively::Palette,
    toolbar,
    window::{BrowserWindow, workspace_swipe},
};

use super::{
    Along, CONTROLS_HEIGHT, ICON_INSET, STRIP_ROW, body, controls, divider, expand_button, half,
    popup_in_rail,
};

/// How round the flyout's corners are, and how far the cut in the page follows them.
pub(crate) const RADIUS: f32 = 14.;
/// The flyout, placed in the window under the toolbar. It starts left of the window's edge, so
/// that only its right corners are round.
pub(crate) fn flyout(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    div()
        .id("rail-flyout")
        .absolute()
        .left(px(-RADIUS))
        .top(px(toolbar::HEIGHT))
        .bottom(px(GUTTER))
        // The border, the padding that puts the content back at the window's edge, the content,
        // and the other border.
        .w(px(1. + (RADIUS - 1.) + TABS_WIDTH + 1.))
        .pl(px(RADIUS - 1.))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(rgb(palette.outline))
        .bg(chrome::canvas(palette, browser.tabs.workspace()))
        .shadow(palette.panel_lift())
        .occlude()
        .on_hover(cx.listener(|view, hovered, window, cx| view.hover_flyout(*hovered, window, cx)))
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                view.show_context(Popup::TabBar, event.position, window, cx);
            }),
        )
        .child(browser.tab_drag.rects.strip().absolute().size_full())
        .child(workspace_swipe::watch(cx))
        // The cut takes in the border, which would otherwise be under the page.
        .child(
            div()
                .absolute()
                .top(px(-1.))
                .left(px(-1.))
                .right(px(-1.))
                .bottom(px(-1.))
                .child(browser.viewport.capture_overlay(RADIUS as i32 + 1)),
        )
        .child(
            div()
                .relative()
                .w(px(TABS_WIDTH))
                .h_full()
                .flex()
                .flex_col()
                .child(controls_of(palette, cx))
                .child(divider(palette))
                .child(body(browser, palette, cx))
                .children(popup_in_rail(browser, CONTROLS_HEIGHT, palette, cx)),
        )
}

/// The three controls at the top: the one that docks the sidebar, Tab groups, and Tab search,
/// each as wide as the sidebar and named.
fn controls_of(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    controls(
        expand_button(palette, cx),
        half(
            named("flyout-groups", "tab-groups", "Tab groups", palette),
            Along::Column,
            false,
        )
        .on_click(
            cx.listener(|view, _, window, cx| view.toggle_popup(Popup::TabGroups, window, cx)),
        ),
        half(
            named("flyout-search", "tab-search", "Tab search", palette),
            Along::Column,
            true,
        )
        .on_click(cx.listener(|view, _, window, cx| view.toggle_tab_search(window, cx))),
    )
}

/// A control as a row, still to be rounded as the half of a pair. Its icon is where the tile's
/// is in the collapsed sidebar.
pub(super) fn named(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(STRIP_ROW))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.))
        .pl(px(ICON_INSET))
        .pr(px(10.))
        .bg(rgb(palette.surface))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .child(icon(glyph, 16., palette.ink))
        .child(label)
}
