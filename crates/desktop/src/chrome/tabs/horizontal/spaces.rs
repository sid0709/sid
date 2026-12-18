//! The start of the strip: the button of the tab actions, and the group of spaces, each a chip with
//! its glyph in its ink, the space in front showing its name.

use design_tokens::{Fills, Tokens, shadow, strip};
use gpui::{Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px, rgb};

use crate::{
    chrome::{plain, popup::Popup, space_glyph, space_ink, tabs::DraggedTab},
    hint::hint,
    icons::icon,
    lively::Palette,
    locale::t,
    window::BrowserWindow,
};

use super::groups::estimate;

/// A chip that is not in front: its glyph with 6 px each side, never narrower than this.
const CHIP_MIN: f32 = 30.;
/// The chip in front without its name: the glyph with 8 px each side.
const FRONT_BARE: f32 = 8. + 16. + 8.;
/// A chip's height, and the width of the button that adds a space.
const CHIP_HEIGHT: f32 = 28.;
const ADD_WIDTH: f32 = 26.;
/// What the group of chips has round them and between them.
const GROUP_PAD: f32 = 2.;
const GROUP_GAP: f32 = 2.;
/// The front chip: 8 px, the 16 px glyph, a gap of 6, the name, 10 px.
const FRONT_PAD: f32 = 8. + 16. + 6. + 10.;
/// A little more than the name's estimate, so that the strip never takes the room of the button
/// that follows it.
const NAME_CUSHION: f32 = 4.;
/// A name shown on the chip in front is cut at this width.
const NAME_MAX: f32 = 120.;
/// The window must be this wide for the front chip to show its name.
const NAMES_FROM: f32 = 760.;

pub(super) fn shows_names(width: f32) -> bool {
    width >= NAMES_FROM
}

/// How wide the group of spaces is drawn.
pub(super) fn width(browser: &BrowserWindow, names: bool) -> f32 {
    let front = browser.tabs.workspace();
    let chips: f32 = browser
        .workspace_names()
        .enumerate()
        .map(|(index, name)| {
            if index != front {
                CHIP_MIN
            } else if names {
                FRONT_PAD + estimate(name, 24).min(NAME_MAX) + NAME_CUSHION
            } else {
                FRONT_BARE
            }
        })
        .sum();
    let items = browser.workspace_names().count() as f32 + 1.;
    2. * GROUP_PAD + chips + ADD_WIDTH + (items - 1.) * GROUP_GAP
}

/// The button that opens the search of tabs, as the canvas's "Tab actions".
pub(super) fn tab_actions(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    let open = browser.popup == Some(Popup::TabSearch);
    div()
        .id("tab-actions")
        .flex_none()
        .size(strip::ACTIONS_BUTTON)
        .flex()
        .items_center()
        .justify_center()
        .rounded(strip::ACTIONS_RADIUS)
        .cursor_pointer()
        .bg(if open {
            fills.actions_open
        } else {
            fills.actions
        })
        .hover(move |style| style.bg(fills.actions_hover))
        .child(icon("tab-actions", 16., palette.ink))
        .when(!open && browser.popup.is_none(), |button| {
            button.tooltip(hint(
                t("Search tabs"),
                browser.viewport.overlay_cell(),
                palette.dark,
            ))
        })
        .on_click(cx.listener(|view, _, window, cx| view.toggle_tab_search(window, cx)))
}

/// The spaces as a group of chips: a click on one goes to it, tabs dropped on one move to it, a
/// right click lists them, and the last button adds one.
pub(super) fn group(
    browser: &BrowserWindow,
    names: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    let front = browser.tabs.workspace();
    div()
        .id("tab-workspaces")
        .flex_none()
        .flex()
        .items_center()
        .gap(px(GROUP_GAP))
        .p(px(GROUP_PAD))
        .rounded(px(10.))
        .bg(fills.group)
        .on_mouse_down(
            gpui::MouseButton::Right,
            cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                view.show_context(Popup::Workspaces, event.position, window, cx);
            }),
        )
        .children(
            browser
                .workspace_names()
                .enumerate()
                .map(|(index, name)| chip(index, name, index == front, names, palette, cx)),
        )
        .child(add(browser, palette, cx))
}

fn chip(
    index: usize,
    name: &str,
    front: bool,
    names: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let (fills, tokens) = (Fills::of(palette.dark), Tokens::of(palette.dark));
    let ink = space_ink(index, palette.dark);
    let glyph = match space_glyph(index) {
        Some(glyph) => {
            icon(glyph, 16., if front { ink } else { plain(tokens.ink_icon) }).into_any_element()
        }
        None => div()
            .flex_none()
            .size(px(10.))
            .rounded_full()
            .bg(rgb(if front { ink } else { plain(tokens.ink_icon) }))
            .into_any_element(),
    };
    div()
        .id(("workspace", index))
        .flex_none()
        .h(px(CHIP_HEIGHT))
        .min_w(px(CHIP_MIN))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .rounded(px(8.))
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .when(front, |chip| {
            chip.bg(tokens.card)
                .shadow(shadow(tokens.chosen_edge))
                .pl(px(8.))
                .pr(px(if names { 10. } else { 8. }))
        })
        .when(!front, |chip| {
            chip.px(px(6.))
                .hover(move |style| style.bg(fills.ghost))
                .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(fills.ghost))
        })
        .child(glyph)
        .when(front && names, |chip| {
            chip.child(
                div()
                    .max_w(px(NAME_MAX))
                    .truncate()
                    .text_color(rgb(ink))
                    .child(SharedString::from(name.to_owned())),
            )
        })
        .on_click(cx.listener(move |view, _, window, cx| view.switch_workspace(index, window, cx)))
        .on_drop(cx.listener(move |view, dragged: &DraggedTab, window, cx| {
            // The tabs dragged are this one, or the picked ones when it is one of them.
            view.tab_drop_taken();
            let mut moved = false;
            for id in view.tabs.targets(dragged.0) {
                moved |= view.tabs.move_to_workspace(id, index);
            }
            if moved {
                view.selection_changed(window, cx);
            }
        }))
}

/// The button that adds a space: the name is asked for under it.
fn add(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Stateful<Div> {
    let (fills, tokens) = (Fills::of(palette.dark), Tokens::of(palette.dark));
    div()
        .id("add-workspace")
        .flex_none()
        .w(px(ADD_WIDTH))
        .h(px(CHIP_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |style| style.bg(fills.ghost))
        .child(icon("plus", 14., plain(tokens.ink_icon)))
        .child(browser.popup_openers.mark(Popup::AddWorkspace))
        .on_click(
            cx.listener(|view, _, window, cx| {
                view.begin_input(Popup::AddWorkspace, "", window, cx)
            }),
        )
}
