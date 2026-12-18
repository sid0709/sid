//! The parts for typing and asking: a field of a form, the primary button that sends a sheet, a
//! button with only an icon, a sheet over the section, and the line that says how a change went.
//! Like the other parts they take what they show and what a press does, and nothing of the
//! window.

use design_tokens::{Tokens, radius, shadow, text};
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, Pixels, SharedString, Stateful,
    Window, div, prelude::*, px, relative,
};

use super::parts::icon;

/// A field of a form. Until it is pressed it shows what it holds, or what it is for while it is
/// empty; pressed, `typing` is the field typed in, with whether it has the keyboard.
pub(super) fn field(
    tk: Tokens,
    id: impl Into<ElementId>,
    (held, placeholder): (SharedString, &'static str),
    width: Pixels,
    typing: Option<(AnyElement, bool)>,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let focused = typing.as_ref().is_some_and(|(_, focused)| *focused);
    let field = div()
        .id(id)
        .flex_none()
        .w(width)
        .h(px(36.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(radius::FIELD)
        .bg(tk.card)
        .border_1()
        .border_color(if focused { tk.ink } else { tk.hairline_control })
        .text_size(text::DETAIL.size)
        .line_height(text::DETAIL.line_height)
        .overflow_hidden()
        .cursor_text();
    match typing {
        Some((editor, _)) => field.child(div().flex_1().min_w_0().child(editor)),
        None => {
            let empty = held.is_empty();
            field.on_click(press).child(
                div()
                    .min_w_0()
                    .truncate()
                    .when(empty, |shown| shown.text_color(tk.ink_tertiary))
                    .child(if empty {
                        SharedString::from(placeholder)
                    } else {
                        held
                    }),
            )
        }
    }
}

/// The button that does what a sheet is for: ink, with the card's colour on it.
pub(super) fn primary_button(
    tk: Tokens,
    medium: FontWeight,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(34.))
        .px(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::PILL)
        .bg(tk.primary)
        .text_color(tk.on_primary)
        .text_size(text::DETAIL.size)
        .line_height(text::DETAIL.line_height)
        .font_weight(medium)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |style| style.bg(tk.primary_hover))
        .on_click(press)
        .child(label.into())
}

/// A round button with only an icon, such as the pencil that edits a row and the bin that
/// removes it.
pub(super) fn icon_button(
    tk: Tokens,
    id: impl Into<ElementId>,
    glyph: &'static str,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .size(px(32.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::PILL)
        .cursor_pointer()
        .hover(move |style| style.bg(tk.fill_hover))
        .on_click(press)
        .child(icon(glyph, 15., tk.ink_icon))
}

/// A sheet over the section, on a scrim that takes every press under it: its title, what it says,
/// what is in it, and its buttons at the end.
pub(super) fn sheet(
    tk: Tokens,
    (title, line): (SharedString, Option<SharedString>),
    body: Vec<AnyElement>,
    actions: Vec<AnyElement>,
) -> Stateful<Div> {
    div()
        .id("native-settings-sheet")
        .absolute()
        .inset_0()
        .occlude()
        .p(px(16.))
        .flex()
        .items_center()
        .justify_center()
        .bg(tk.scrim)
        .child(
            div()
                .w(px(420.))
                .max_w(relative(1.))
                .p(px(18.))
                .flex()
                .flex_col()
                .gap(px(12.))
                .rounded(radius::SHEET)
                .bg(tk.card)
                .border_1()
                .border_color(tk.hairline)
                .shadow(shadow(tk.shadow_sheet))
                .child(
                    div()
                        .text_size(px(18.))
                        .line_height(px(24.))
                        .font_weight(text::SEMIBOLD)
                        .child(title),
                )
                .when_some(line, |sheet, line| {
                    sheet.child(
                        div()
                            .text_size(text::DETAIL.size)
                            .line_height(text::DETAIL.line_height)
                            .text_color(tk.ink_secondary)
                            .child(line),
                    )
                })
                .children(body)
                .child(
                    div()
                        .pt(px(4.))
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .children(actions),
                ),
        )
}

/// What the last change said, over the section: on a tile, or on a red wash when it was not taken.
pub(super) fn feedback(tk: Tokens, said: SharedString, error: bool) -> Div {
    div()
        .px(px(14.))
        .py(px(10.))
        .rounded(radius::FIELD)
        .bg(if error { tk.error_wash } else { tk.tile })
        .text_color(if error { tk.error } else { tk.ink })
        .text_size(text::DETAIL.size)
        .line_height(text::DETAIL.line_height)
        .child(said)
}
