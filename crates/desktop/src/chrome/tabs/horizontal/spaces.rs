//! The group of spaces in the strip, each a chip with its glyph in its ink, the space in front
//! showing its name. As at the foot of the sidebar, a press on the glyph of the space in front
//! offers others, and a press on its name types over it.

use design_tokens::{Fills, Tokens, shadow, strip};
use gpui::{Context, Div, FontWeight, MouseButton, SharedString, Stateful, div, prelude::*, px};

use crate::{
    chrome::{
        name_field::{self, INSET},
        plain,
        popup::Popup,
        space_ink,
        tabs::{DraggedTab, list_spaces},
        workspace_mark::Mark,
    },
    hint::hint,
    icons::icon,
    lively::Palette,
    locale::t,
    window::{
        BrowserWindow,
        workspace_name::{NameEdit, NamePlace},
    },
};

use super::{
    groups::estimate,
    layout::{MIN_ACTIVE_WIDTH, MIN_TAB_WIDTH, row},
};

/// A chip that is not in front: its glyph with 6 px each side, never narrower than this.
const CHIP_MIN: f32 = 30.;
/// The chip in front without its name: the glyph with 6 px each side, which is not as wide as
/// the least a chip is.
const FRONT_BARE: f32 = CHIP_MIN;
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
/// The square of the glyph of the chip in front, which is its button.
const GLYPH_BUTTON: f32 = 24.;
/// The field the name of the space in front is typed over in, and the chip round it.
const EDIT_WIDTH: f32 = NAME_MAX + 2. * INSET;
const FRONT_EDIT: f32 = 4. + GLYPH_BUTTON + 2. + EDIT_WIDTH + 4.;
/// Whether the chip in front shows its name. The canvas draws it so only in a window wider than
/// 1,320 px, and as its glyph alone at 1,320 and under, which left the space in front without its
/// name in the windows people mostly work in. Here it has its name as long as the strip, with the
/// name, still has room for the tab in front at its least width and one tab beside it.
pub(super) fn shows_names(browser: &BrowserWindow, strip_width: f32, leading: f32) -> bool {
    names_fit(strip_width, leading, width(browser, true))
}

/// Whether a strip `strip_width` wide, with the window's buttons `leading` wide before it, has the
/// room for those tabs after a group of spaces that is `with_names` wide.
fn names_fit(strip_width: f32, leading: f32, with_names: f32) -> bool {
    row(strip_width, leading, with_names, 0.).limit >= MIN_ACTIVE_WIDTH + MIN_TAB_WIDTH
}

/// How wide the group of spaces is drawn.
pub(super) fn width(browser: &BrowserWindow, names: bool) -> f32 {
    let front = browser.tabs.workspace();
    let typed_over = NameEdit {
        index: front,
        place: NamePlace::Strip,
    };
    let editing = browser.workspace_edit == Some(typed_over);
    let chips: f32 = browser
        .workspace_names()
        .enumerate()
        .map(|(index, name)| {
            if index != front {
                CHIP_MIN
            } else if editing {
                FRONT_EDIT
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
        .rounded(strip::SPACES_RADIUS)
        .bg(fills.group)
        .on_mouse_down(MouseButton::Right, list_spaces(cx))
        .children(browser.workspace_names().enumerate().map(|(index, name)| {
            let mark = browser.workspace_mark(index);
            chip(
                browser,
                index,
                name,
                mark,
                index == front,
                names,
                palette,
                cx,
            )
        }))
        .child(add(browser, palette, cx))
}

#[allow(clippy::too_many_arguments)]
fn chip(
    browser: &BrowserWindow,
    index: usize,
    name: &str,
    mark: Mark,
    front: bool,
    names: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let (fills, tokens) = (Fills::of(palette.dark), Tokens::of(palette.dark));
    div()
        .id(("workspace", index))
        .flex_none()
        .h(px(CHIP_HEIGHT))
        .min_w(px(CHIP_MIN))
        .flex()
        .items_center()
        .justify_center()
        .rounded(strip::SPACE_RADIUS)
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .map(|chip| {
            if front {
                let chip = chip.bg(tokens.card).shadow(shadow(tokens.shadow_chip));
                in_front(chip, browser, index, name, mark, names, palette, cx)
            } else {
                chip.px(px(6.))
                    .hover(move |style| style.bg(fills.ghost))
                    .drag_over::<DraggedTab>(move |style, _, _, _| style.bg(fills.ghost))
                    .child(mark.element(16., plain(tokens.ink_icon)))
            }
        })
        .on_click(cx.listener(move |view, _, window, cx| view.switch_workspace(index, window, cx)))
        .on_drop(cx.listener(move |view, dragged: &DraggedTab, window, cx| {
            // The tabs dragged are this one, or the picked ones when it is one of them.
            view.tab_drop_taken();
            let mut moved = false;
            for id in view.tabs.targets(view.dragged_grab(dragged.0)) {
                moved |= view.tabs.move_to_workspace(id, index);
            }
            if moved {
                view.selection_changed(window, cx);
            }
        }))
}

/// What the chip of the space in front holds: its glyph, which offers others, and its name,
/// which is typed over when pressed.
#[allow(clippy::too_many_arguments)]
fn in_front(
    chip: Stateful<Div>,
    browser: &BrowserWindow,
    index: usize,
    name: &str,
    mark: Mark,
    names: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let (fills, tokens) = (Fills::of(palette.dark), Tokens::of(palette.dark));
    let glyph = div()
        .id(("workspace-strip-icon", index))
        .flex_none()
        .size(px(GLYPH_BUTTON))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(7.))
        .cursor_pointer()
        .hover(move |style| style.bg(fills.ghost))
        // The glyph has the space's ink, the name the plain one, as the canvas has it.
        .child(mark.element(16., space_ink(index, palette.dark)))
        .child(browser.popup_openers.mark(Popup::WorkspaceIcon(index)))
        .when(browser.popup.is_none(), |glyph| {
            glyph.tooltip(hint(
                t("Change Icon"),
                browser.viewport.overlay_cell(),
                palette.dark,
            ))
        })
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_click(cx.listener(move |view, _, window, cx| {
            cx.stop_propagation();
            view.toggle_popup(Popup::WorkspaceIcon(index), window, cx)
        }));
    let chip = chip.child(glyph);
    let field = name_field::editor(
        browser,
        index,
        NamePlace::Strip,
        Some(EDIT_WIDTH),
        palette,
        cx,
    );
    if let Some(field) = field {
        return chip.gap(px(2.)).px(px(4.)).child(field);
    }
    if !names {
        return chip.px(px(3.));
    }
    let label = div()
        .id(("workspace-strip-name", index))
        .min_w_0()
        .pl(px(2.))
        .pr(px(INSET));
    let label = name_field::pressable(label, index, NamePlace::Strip, palette, cx)
        .when(browser.popup.is_none(), |label| {
            label.tooltip(hint(
                t("Rename"),
                browser.viewport.overlay_cell(),
                palette.dark,
            ))
        })
        .child(
            div()
                .max_w(px(NAME_MAX))
                .truncate()
                .text_color(tokens.ink)
                .child(SharedString::from(name.to_owned())),
        );
    chip.px(px(4.)).child(label)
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
        .rounded(strip::SPACE_RADIUS)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The group of spaces with the name of the one in front shown: Main, and one more.
    fn with_names() -> f32 {
        2. * GROUP_PAD
            + FRONT_PAD
            + estimate("Main", 24).min(NAME_MAX)
            + NAME_CUSHION
            + CHIP_MIN
            + ADD_WIDTH
            + 2. * GROUP_GAP
    }

    #[test]
    fn the_space_in_front_has_its_name_in_the_windows_people_work_in() {
        // The canvas hid the name at 1,320 px and under; a window of 1,000 has room to spare.
        for width in [1320., 1000., 800., 600.] {
            assert!(names_fit(width, 78., with_names()), "{width} px");
        }
    }

    #[test]
    fn it_is_a_glyph_alone_where_the_name_would_leave_the_tabs_no_room() {
        assert!(!names_fit(420., 78., with_names()));
        // A longer name takes more of the room: where Main fits, a name of many words does not.
        let long = 2. * GROUP_PAD
            + FRONT_PAD
            + NAME_MAX
            + NAME_CUSHION
            + CHIP_MIN
            + ADD_WIDTH
            + 2. * GROUP_GAP;
        assert!(names_fit(530., 78., with_names()) && !names_fit(530., 78., long));
    }
}
