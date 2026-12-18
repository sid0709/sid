//! The small pieces Full Agent's screens share, drawn from the design tokens: a card, the buttons (an ink one, one
//! with a line, one on the ground, one for an icon), a link, a pill that names a state, Sid's mark and the tip
//! that a pointer at rest brings up.

use crate::named::Named as _;
use design_tokens::{radius, shadow, text};
use gpui::{
    AnyView, App, ClickEvent, Div, FontWeight, IntoElement, Render, SharedString, Stateful, Window,
    div, prelude::*, px,
};

use crate::{assets::sf_icon, theme::SfTheme};

/// A card on the ground: white, with the canvas's soft shadow and no line.
pub(super) fn panel(theme: SfTheme) -> Div {
    div()
        .flex()
        .flex_col()
        .min_h_0()
        .rounded(radius::CARD)
        .bg(theme.card)
        .shadow(shadow(theme.t.pane_edge))
        .overflow_hidden()
}

/// A button of a card: the one the card is most for (`primary`) is ink, a quiet one has a line.
pub(super) fn button(
    id: impl Into<SharedString>,
    words: impl Into<SharedString>,
    primary: bool,
    theme: SfTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let name = id.clone();
    let button = div()
        .id(id)
        .named(move || name.to_string())
        .flex_none()
        .h(px(32.))
        .px(px(14.))
        .rounded(radius::button(32.))
        .flex()
        .items_center()
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .cursor_pointer()
        .child(words.into())
        .on_click(on_click);
    if primary {
        button
            .bg(theme.t.primary)
            .text_color(theme.t.on_primary)
            .hover(move |style| style.bg(theme.t.primary_hover))
    } else {
        button
            .border_1()
            .border_color(theme.t.hairline_strong)
            .text_color(theme.ink)
            .hover(move |style| style.bg(theme.t.hover_ghost))
    }
}

/// A button laid on the ground, as the header's are: white at .6 over the colour of the space.
pub(super) fn chip(
    id: impl Into<SharedString>,
    words: impl Into<SharedString>,
    theme: SfTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let name = id.clone();
    let wash = design_tokens::Fills::of(theme.dark).wash;
    div()
        .id(id)
        .named(move || name.to_string())
        .flex_none()
        .h(px(32.))
        .px(px(14.))
        .rounded(radius::button(32.))
        .flex()
        .items_center()
        .gap(px(6.))
        .bg(wash)
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.ink)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |style| style.bg(theme.card))
        .child(words.into())
        .on_click(on_click)
}

/// A button for an icon, with what it does said when the pointer rests on it.
pub(super) fn round(
    id: impl Into<SharedString>,
    glyph: &'static str,
    help: &'static str,
    theme: SfTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let name = id.clone();
    div()
        .id(id)
        .named(move || name.to_string())
        .flex_none()
        .size(px(32.))
        .rounded(radius::button(32.))
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .hover(move |style| style.bg(theme.t.hover_ghost))
        .child(sf_icon(glyph, 16., theme.t.ink_icon))
        .tooltip(hint(help, theme))
        .on_click(on_click)
}

/// Words that act: a quiet link.
pub(super) fn link(
    id: impl Into<SharedString>,
    words: impl Into<SharedString>,
    theme: SfTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let name = id.clone();
    div()
        .id(id)
        .named(move || name.to_string())
        .flex_none()
        .py(px(4.))
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.ink2)
        .cursor_pointer()
        .hover(move |style| style.text_color(theme.ink))
        .child(words.into())
        .on_click(on_click)
}

/// Sid's mark beside what he says: the agent's, as the panel has it, `turn` degrees round while a mission works.
pub(super) fn sid(size: f32, turn: f32) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .child(design_ui::agent_mark(px(size), turn))
}

/// A few words shown while the pointer rests on a control: a pill of ink with the card's colour as its text.
struct Tip {
    text: SharedString,
    theme: SfTheme,
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .max_w(px(300.))
            .px(px(10.))
            .py(px(3.))
            .rounded(px(12.))
            .bg(self.theme.t.primary)
            .font_family(text::FAMILY)
            .text_size(px(12.))
            .line_height(px(18.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(self.theme.t.on_primary)
            .child(self.text.clone())
    }
}

pub(super) fn hint(
    words: impl Into<SharedString>,
    theme: SfTheme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let words = words.into();
    move |_, cx| {
        let text = words.clone();
        cx.new(|_| Tip { text, theme }).into()
    }
}
