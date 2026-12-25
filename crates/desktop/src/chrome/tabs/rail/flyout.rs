//! The flyout: the collapsed sidebar opened over the page while the pointer rests on it.
//!
//! It is the collapsed sidebar widened in place. The controls at its top are the tiles of the
//! collapsed sidebar with their names beside them, in the same places, and what is under them is
//! the expanded sidebar's body and its foot. It floats over the page, which keeps its place, so the
//! page is cut open where it is drawn. It opens and closes by widening from the collapsed sidebar's
//! width to its own, with its content laid out at its full width and shown as far as it reaches, so
//! each icon stays where it is as the names come out beside them.

use design_tokens::{Fills, rail};
use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use crate::{
    chrome::{COLLAPSED_WIDTH, GUTTER, KeepsPress, RAIL_PAD, TABS_WIDTH, drag_under, popup::Popup},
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

/// How wide the flyout's content shows when it is `reveal` open, from 0 (the collapsed sidebar's
/// width) to 1 (its own).
fn shown_width(reveal: f32) -> f32 {
    COLLAPSED_WIDTH + (TABS_WIDTH - COLLAPSED_WIDTH) * reveal.clamp(0., 1.)
}

/// How opaque the flyout is when it is `reveal` open: it takes the collapsed sidebar's place over
/// the first third of its opening, and gives it back over the last third of its closing.
fn shade(reveal: f32) -> f32 {
    (reveal * 3.).clamp(0., 1.)
}

/// The flyout, placed in the window under the toolbar. It starts left of the window's edge, so
/// that only its right corners are round. `reveal` is how far open it is, 0 to 1, and `height` is
/// the window's.
pub(crate) fn flyout(
    browser: &BrowserWindow,
    palette: Palette,
    reveal: f32,
    height: f32,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    div()
        .id("rail-flyout")
        .absolute()
        .left(px(-RADIUS))
        .top(px(toolbar::HEIGHT))
        .bottom(px(GUTTER))
        // The border, the padding that puts the content back at the window's edge, the content as
        // far as it shows, and the other border.
        .w(px(1. + (RADIUS - 1.) + shown_width(reveal) + 1.))
        .pl(px(RADIUS - 1.))
        .rounded(px(RADIUS))
        .border_1()
        .border_color(rgb(palette.outline))
        .bg(rgb(palette.canvas))
        .shadow(palette.panel_lift())
        .overflow_hidden()
        .when(shade(reveal) < 1., |flyout| flyout.opacity(shade(reveal)))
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
        // The cut takes in the border, which would otherwise be under the page: it is where the
        // card's own edge is, and as round.
        .child(
            div()
                .absolute()
                .top(px(-1.))
                .left(px(-1.))
                .right(px(-1.))
                .bottom(px(-1.))
                .child(
                    browser
                        .viewport
                        .capture_overlay(RADIUS as i32, &palette.panel_lift()),
                ),
        )
        // It is the sidebar opened, and what it leaves empty moves the window as the sidebar's does.
        .child(drag_under())
        .child(
            div()
                .relative()
                .w(px(TABS_WIDTH))
                .h_full()
                .flex_none()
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
                    Hang::of(browser, CONTROLS_HEIGHT + 1. + RAIL_PAD, height),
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
            .keeps_press()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flyout_widens_from_the_collapsed_sidebar_to_its_own_width() {
        assert_eq!(shown_width(0.), COLLAPSED_WIDTH);
        assert_eq!(shown_width(1.), TABS_WIDTH);
        let half = shown_width(0.5);
        assert!(COLLAPSED_WIDTH < half && half < TABS_WIDTH);
        // A reveal past its ends, as a spring would leave, does not push the flyout out of them.
        assert_eq!(shown_width(1.4), TABS_WIDTH);
        assert_eq!(shown_width(-0.2), COLLAPSED_WIDTH);
    }

    #[test]
    fn the_flyout_takes_the_collapsed_sidebars_place_in_a_third_of_its_opening() {
        assert_eq!(shade(0.), 0.);
        assert!(shade(0.1) > 0. && shade(0.1) < 1.);
        assert_eq!(shade(1. / 3.), 1.);
        assert_eq!(shade(1.), 1.);
    }
}
