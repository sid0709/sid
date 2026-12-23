//! The pieces of the panel's view that stand alone: a line of what a run is doing, the panel's text
//! button, and a way to begin in an empty chat.

use design_tokens::{Tokens, radius};
use gpui::{Div, ElementId, FontWeight, Stateful, div, prelude::*, px, rgb};

use super::super::sent::Suggestion;
use crate::{
    chrome::KeepsPress,
    icons::icon,
    lively::{ACCENT, Palette},
};

/// A line of what a run is doing, behind a dot. Its words are drawn by the caller, so that they
/// can be selected with the rest of the conversation (`Words::text`).
pub(super) fn activity(palette: Palette, words: Div) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(10.))
        .text_size(px(13.))
        .text_color(Tokens::of(palette.dark).ink_secondary)
        .child(
            div()
                .flex_none()
                .pt(px(7.))
                .child(div().size(px(6.)).rounded_full().bg(rgb(ACCENT))),
        )
        .child(div().min_w_0().line_height(px(20.)).child(words))
}

/// A button with words, on the panel's flow: the control's own line, and a wash under the pointer.
pub(in crate::sidebar) fn text_button(
    id: String,
    text: String,
    palette: Palette,
) -> gpui::Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    div()
        .id(gpui::SharedString::from(id))
        .h(px(30.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(radius::button(30.))
        .border_1()
        .border_color(tokens.hairline_strong)
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(move |style| style.bg(tokens.hover_ghost))
        .child(text)
        .keeps_press()
}

/// A way to begin in an empty chat: a tile with its mark, in ink where Sid is to act on the page, and the words that go
/// to the field.
pub(super) fn suggestion(id: ElementId, way: &Suggestion, palette: Palette) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    let (ground, mark) = if way.acts {
        (tokens.primary, icon(way.glyph, 14., palette.surface))
    } else {
        (tokens.hover_ghost, icon(way.glyph, 16., palette.ink))
    };
    div()
        .id(id)
        .w_full()
        .min_h(px(52.))
        // The line is drawn inside the row and has its point of the room in it.
        .px(px(11.))
        .py(px(7.))
        .flex()
        .items_center()
        .gap(px(12.))
        .rounded(radius::FIELD)
        .border_1()
        .border_color(tokens.hairline_card)
        .cursor_pointer()
        .hover(move |style| style.bg(tokens.hover_ghost))
        .keeps_press()
        .child(
            div()
                .flex_none()
                .size(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(9.))
                .bg(ground)
                .debug_selector(|| format!("tile {}", way.glyph))
                .child(mark),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(13.))
                .line_height(px(18.))
                .font_weight(FontWeight::MEDIUM)
                .debug_selector(|| format!("words {}", way.glyph))
                .child(way.words),
        )
}
