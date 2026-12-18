//! The parts for a choice: chips for a few choices side by side, and a menu for more, a field that
//! shows the one chosen and, open, the list of all of them under it. Like the other parts they take
//! what they show and what a press does, and nothing of the window.

use design_tokens::{Tokens, radius, shadow, text};
use gpui::{
    AnchoredPositionMode, App, Corner, Div, ElementId, FontWeight, MouseButton, MouseDownEvent,
    Pixels, SharedString, Size, Window, anchored, deferred, div, point, prelude::*, px,
};

use super::parts::{Press, icon};

/// What a press on the veil under an open menu does.
pub(super) type PressDown = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App) + 'static>;

/// The height of a menu's field, from whose bottom its list hangs.
const FIELD_HEIGHT: Pixels = px(36.);

/// One of the choices: its name, whether it is the one chosen, and what choosing it does.
pub(super) struct Choice {
    pub label: SharedString,
    pub chosen: bool,
    pub press: Press,
}

/// A menu that is open: the window's size, which the veil under the list covers, and what a press
/// on the veil does (it closes the menu).
pub(super) struct Open {
    pub window: Size<Pixels>,
    pub close: PressDown,
}

/// A choice of a few: chips side by side, the chosen one ink, wrapping when they do not fit.
pub(super) fn chips(
    tk: Tokens,
    medium: FontWeight,
    id: SharedString,
    choices: Vec<Choice>,
    disabled: bool,
) -> Div {
    div()
        .flex()
        .flex_wrap()
        .justify_end()
        .gap(px(6.))
        .max_w(px(360.))
        .when(disabled, |row| row.opacity(0.5))
        .children(choices.into_iter().enumerate().map(|(index, choice)| {
            let chip = div()
                .id(ElementId::NamedInteger(id.clone(), index as u64))
                .h(px(32.))
                .px(px(12.))
                .flex()
                .items_center()
                .rounded(radius::PILL)
                .border_1()
                .text_size(text::DETAIL.size)
                .line_height(text::DETAIL.line_height)
                .font_weight(medium)
                .whitespace_nowrap();
            let chip = if choice.chosen {
                chip.bg(tk.primary)
                    .border_color(tk.primary)
                    .text_color(tk.on_primary)
            } else {
                chip.bg(tk.card)
                    .border_color(tk.hairline_strong)
                    .text_color(tk.ink)
                    .when(!disabled, |chip| {
                        chip.hover(move |style| style.bg(tk.fill_hover))
                    })
            };
            chip.when(!disabled, |chip| {
                chip.cursor_pointer().on_click(choice.press)
            })
            .child(choice.label)
        }))
}

/// A menu of choices: a field that shows the one chosen. Open, the list of all of them is drawn
/// under it, its right edge at the field's, over everything else, above a veil that closes it
/// when pressed anywhere but the list.
pub(super) fn menu(
    tk: Tokens,
    medium: FontWeight,
    id: SharedString,
    choices: Vec<Choice>,
    open: Option<Open>,
    toggle: Press,
) -> Div {
    let shown = choices
        .iter()
        .find(|choice| choice.chosen)
        .map(|choice| choice.label.clone())
        .unwrap_or_default();
    let field = div()
        .id(id.clone())
        .h(FIELD_HEIGHT)
        .min_w(px(160.))
        .max_w(px(280.))
        .px(px(12.))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .rounded(radius::FIELD)
        .bg(tk.card)
        .border_1()
        .border_color(if open.is_some() {
            tk.ink
        } else {
            tk.hairline_control
        })
        .text_size(text::DETAIL.size)
        .line_height(text::DETAIL.line_height)
        .font_weight(medium)
        .cursor_pointer()
        .on_click(toggle)
        .child(div().min_w_0().truncate().child(shown))
        .child(icon("chevron-down", 12., tk.ink_icon));
    let menu = div().relative().child(field);
    let Some(open) = open else {
        return menu;
    };
    let list = div()
        .id(SharedString::from(format!("{id}-list")))
        .occlude()
        .min_w(px(200.))
        .max_h(px(320.))
        .overflow_y_scroll()
        .p(px(4.))
        .flex()
        .flex_col()
        .rounded(radius::FIELD)
        .bg(tk.card)
        .border_1()
        .border_color(tk.hairline)
        .shadow(shadow(tk.shadow_pop))
        .text_size(text::DETAIL.size)
        .line_height(text::DETAIL.line_height)
        .children(choices.into_iter().enumerate().map(|(index, choice)| {
            div()
                .id(ElementId::NamedInteger(
                    SharedString::from(format!("{id}-choice")),
                    index as u64,
                ))
                .flex_none()
                .h(px(32.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(radius::SMALL)
                .cursor_pointer()
                .hover(move |style| style.bg(tk.fill_hover))
                .on_click(choice.press)
                .child(
                    div()
                        .w(px(14.))
                        .flex_none()
                        .when(choice.chosen, |mark| mark.child(icon("check", 14., tk.ink))),
                )
                .child(
                    div()
                        .truncate()
                        .when(choice.chosen, |label| label.font_weight(text::SEMIBOLD))
                        .child(choice.label),
                )
        }));
    // Under the list, the veil takes every press, so nothing beneath it is pressed with it.
    let veil = div()
        .id(SharedString::from(format!("{id}-veil")))
        .occlude()
        .w(open.window.width)
        .h(open.window.height)
        .on_mouse_down(MouseButton::Left, open.close);
    menu.child(
        deferred(
            anchored()
                .position(point(px(0.), px(0.)))
                .position_mode(AnchoredPositionMode::Window)
                .child(veil),
        )
        .with_priority(1),
    )
    // The list hangs from the field's bottom right corner: an anchored element stands where its
    // parent puts it, here a point at that corner and 4 below.
    .child(
        div().absolute().right_0().top(FIELD_HEIGHT + px(4.)).child(
            deferred(
                anchored()
                    .anchor(Corner::TopRight)
                    .snap_to_window_with_margin(px(8.))
                    .child(list),
            )
            .with_priority(2),
        ),
    )
}
