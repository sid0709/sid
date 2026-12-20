//! The spaces at the foot of the sidebar: a button for each, in the order of the list. The one the
//! tabs are in has its name beside its icon, and its icon, pressed, offers others. The others are
//! their icons alone, as they are in the canvas's row of Home, Chat and Calendar: a press on one
//! goes to it, and tabs dropped on one move to it.

use design_tokens::{Fills, Tokens, rail, shadow};
use gpui::{AnyElement, MouseButton};

use super::*;
use crate::{
    chrome::{
        name_field::{self, INSET},
        space_ink,
    },
    hint::hint,
    window::workspace_name::NamePlace,
};

/// How wide the name of the space in front is at most, before it is cut short.
const NAME_MAX: f32 = 96.;
/// How wide the field is while the name is typed over: a little more than the name is let have.
const EDIT_WIDTH: f32 = NAME_MAX + 2. * INSET + 24.;

/// The row of the spaces' buttons, which scrolls when there are more than the foot has room for.
/// A right press on any of them lists the spaces.
pub(super) fn group(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    div()
        .id("workspace-footer")
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(2.))
        .overflow_x_scroll()
        .on_mouse_down(MouseButton::Right, list_spaces(cx))
        .children(
            browser
                .workspace_names()
                .enumerate()
                .map(|(index, name)| button(browser, index, name, palette, cx)),
        )
}

fn button(
    browser: &BrowserWindow,
    index: usize,
    name: &str,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let (tokens, fills) = (Tokens::of(palette.dark), Fills::of(palette.dark));
    let front = index == browser.tabs.workspace();
    let ink = space_ink(index, palette.dark);
    let mark = browser.workspace_mark(index);
    let label = SharedString::from(name.to_owned());
    let button = div()
        .id(("workspace-footer-button", index))
        .flex_none()
        .h(rail::FOOT_BUTTON)
        .flex()
        .items_center()
        .justify_center()
        .rounded(rail::FOOT_RADIUS)
        .drag_over::<DraggedTab>(move |style, _, _, _| style.border_1().border_color(rgb(ink)))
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
        }));
    if !front {
        return button
            .w(rail::FOOT_BUTTON)
            .cursor_pointer()
            .hover(move |style| style.bg(fills.ghost))
            .child(mark.element(16., palette.icon))
            .when(browser.popup.is_none(), |button| {
                button.tooltip(hint(label, browser.viewport.overlay_cell(), palette.dark))
            })
            .on_click(
                cx.listener(move |view, _, window, cx| view.switch_workspace(index, window, cx)),
            );
    }
    // The space in front: its icon, which offers others, and its name, which is typed over when
    // pressed.
    let name: AnyElement = match name_field::editor(
        browser,
        index,
        NamePlace::Foot,
        Some(EDIT_WIDTH),
        palette,
        cx,
    ) {
        Some(field) => text_of_the_name(field, palette).into_any_element(),
        None => name_field::pressable(
            div()
                .id(("workspace-footer-name", index))
                .min_w_0()
                .max_w(px(NAME_MAX + 2. * INSET))
                .px(px(INSET)),
            index,
            NamePlace::Foot,
            palette,
            cx,
        )
        .when(browser.popup.is_none(), |name| {
            name.tooltip(hint(
                t("Rename"),
                browser.viewport.overlay_cell(),
                palette.dark,
            ))
        })
        .child(text_of_the_name(
            div().min_w_0().truncate().child(label),
            palette,
        ))
        .into_any_element(),
    };
    button
        .pl(px(4.))
        .pr(px(4.))
        .gap(px(2.))
        .bg(tokens.card)
        .shadow(shadow(tokens.row_edge))
        .child(
            div()
                .id(("workspace-footer-icon", index))
                .flex_none()
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .cursor_pointer()
                .hover(move |style| style.bg(fills.ghost))
                .child(mark.element(16., ink))
                .child(browser.popup_openers.mark(Popup::WorkspaceIcon(index)))
                .when(browser.popup.is_none(), |icon| {
                    icon.tooltip(hint(
                        t("Change Icon"),
                        browser.viewport.overlay_cell(),
                        palette.dark,
                    ))
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |view, _, window, cx| {
                    cx.stop_propagation();
                    view.toggle_popup(Popup::WorkspaceIcon(index), window, cx)
                })),
        )
        .child(name)
}

/// The text of the name of the space in front: 13 on 18, semibold, in the ink.
fn text_of_the_name<E: Styled>(name: E, palette: Palette) -> E {
    name.text_size(px(13.))
        .line_height(px(18.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette.ink))
}
