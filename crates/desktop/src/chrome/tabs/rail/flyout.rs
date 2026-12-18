//! The flyout: the collapsed sidebar opened over the page while the pointer rests on it.
//!
//! It is the collapsed sidebar widened in place. The controls at its top are the tiles of the
//! collapsed sidebar with their names beside them, in the same places, and what is under them is
//! the expanded sidebar's body and its foot. It floats over the page, which keeps its place, so the
//! page is cut open where it is drawn.

use design_tokens::{Fills, rail};
use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use crate::{
    chrome::{GUTTER, RAIL_PAD, TABS_WIDTH, popup::Popup},
    icons::icon,
    lively::Palette,
    toolbar,
    window::{BrowserWindow, workspace_swipe},
};

use super::{
    CONTROLS_HEIGHT, Hang, ICON_INSET, STRIP_ROW, body, bottom, controls, divider, expand_button,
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
        .bg(rgb(palette.canvas))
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
                .child(controls_of(browser, palette, cx))
                .child(divider(palette))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .gap(rail::GAP)
                        .px(px(RAIL_PAD))
                        .pt(px(RAIL_PAD))
                        .pb(px(RAIL_PAD))
                        .child(body(browser, palette, cx))
                        .child(bottom::foot(browser, palette, cx)),
                )
                .children(popup_in_rail(
                    browser,
                    Hang::of(browser, CONTROLS_HEIGHT + 1. + RAIL_PAD),
                    (RAIL_PAD, RAIL_PAD),
                    palette,
                    cx,
                )),
        )
}

/// The two controls at the top: the one that docks the sidebar, and Tab search, each as wide as
/// the sidebar and named.
fn controls_of(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    controls(
        expand_button(palette, cx),
        named("flyout-search", "tab-search", "Search tabs", palette)
            .child(browser.popup_openers.mark(Popup::TabSearch))
            .on_click(cx.listener(|view, _, window, cx| view.toggle_tab_search(window, cx))),
    )
}

/// A control as a row. Its icon is where the tile's is in the collapsed sidebar.
pub(super) fn named(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    palette: Palette,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    div()
        .id(id)
        .h(px(STRIP_ROW))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.))
        .pl(px(ICON_INSET))
        .pr(px(10.))
        .rounded(rail::ROW_RADIUS)
        .cursor_pointer()
        .hover(move |style| style.bg(fills.ghost))
        .text_size(px(14.))
        .line_height(px(20.))
        .font_weight(FontWeight::MEDIUM)
        .child(icon(glyph, 16., palette.icon))
        .child(crate::locale::t(label))
}
