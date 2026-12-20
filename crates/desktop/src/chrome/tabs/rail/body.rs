//! What the expanded sidebar and the flyout hold between the address and the agent: the favorites
//! as tiles, and under them the list of the space's tabs. When the workspace is swiped to another,
//! they slide in from the side the person swiped from.

use std::time::Duration;

use design_tokens::rail;
use gpui::{Animation, AnimationExt as _, AnyElement};

use super::*;

/// How far the body starts from its place when it slides in.
const SLIDE: f32 = 24.;

pub(super) fn body(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let rows = div()
        .relative()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(rail::GAP)
        .child(favorites(browser, palette, cx))
        .child(tab_list(browser, palette, cx));
    match browser.workspace_swipe.slide() {
        0 => rows.into_any_element(),
        direction => rows
            .with_animation(
                ("workspace-slide", browser.tabs.workspace()),
                Animation::new(Duration::from_millis(220)).with_easing(|t| 1. - (1. - t).powi(3)),
                move |body, t| {
                    body.left(px(f32::from(direction) * SLIDE * (1. - t)))
                        .opacity(0.25 + 0.75 * t)
                },
            )
            .into_any_element(),
    }
}

/// The pinned tabs as big tiles, four to a line, ending with the tile that pins another.
fn favorites(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let active = browser.tabs.active().map(|tab| tab.id);
    let pinned: Vec<_> = browser.tabs.visible().filter(|tab| tab.pinned).collect();
    let slots = pinned.len() + 1;
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(rail::FAVORITE_GAP)
        .children((0..slots.div_ceil(4)).map(|line| {
            div()
                .flex()
                .w_full()
                .gap(rail::FAVORITE_GAP)
                .children((0..4).map(|column| {
                    let i = line * 4 + column;
                    // A tile keeps its press; the place of one that is not there moves the window.
                    if let Some(tab) = pinned.get(i) {
                        browser.flip.part(
                            crate::chrome::flip::Key::Tab(tab.id),
                            favorite(tab, active, browser, palette, cx).keeps_press(),
                        )
                    } else if i == pinned.len() {
                        add_favorite(palette, cx).keeps_press().into_any_element()
                    } else {
                        div().flex_1().into_any_element()
                    }
                }))
        }))
}

/// The list of the space and its tabs, which scrolls. It reaches a little past the sidebar's
/// padding at both sides, so that the shadow of a tab in front is not cut at the edge and the
/// scrollbar is at the sidebar's. The list keeps the presses on it, its rows' and the room between
/// them, so that a tab dragged is not the window dragged; while it is shorter than its room, the
/// room under it is a place to take the window by.
fn tab_list(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let rects = &browser.tab_drag.rects;
    rects.note_scroller(&browser.tab_drag.rail_scroll);
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .mx(px(-4.))
        .mr(px(-6.))
        .child(
            div()
                .id("vertical-tabs")
                .flex_initial()
                .min_h_0()
                // While the tabs move in from the strip, the list shows them on their way.
                .when(!browser.flip.moving(), |list| list.overflow_y_scroll())
                .track_scroll(&browser.tab_drag.rail_scroll)
                .flex()
                .flex_col()
                .gap(rail::ROW_GAP)
                .pl(px(4.))
                .pr(px(6.))
                .pt(px(2.))
                .pb(px(8.))
                .children(list::sections(browser, palette, cx))
                .keeps_press(),
        )
        .child(drag_handle().flex_1().min_h_0())
        .child(rects.viewport().absolute().size_full())
}

fn add_favorite(palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    div()
        .id("pin-favorite")
        .h(rail::FAVORITE_HEIGHT)
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .justify_center()
        .relative()
        .rounded(rail::FAVORITE_RADIUS)
        .cursor_pointer()
        .hover(move |style| style.bg(fills.tile))
        .child(
            embedded("favorite-outline.svg")
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Fill),
        )
        .child(icon("plus", 14., palette.muted))
        .on_click(
            cx.listener(|view, _, window, cx| view.begin_input(Popup::AddFavorite, "", window, cx)),
        )
}
