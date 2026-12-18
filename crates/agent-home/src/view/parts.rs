//! The small pieces Full Agent's panels share: a panel's surface, its buttons, and Sid's mark beside what he says.

use crate::named::Named as _;
use gpui::{ClickEvent, Div, FontWeight, SharedString, Stateful, Window, div, prelude::*, px};

use crate::{assets::mark, theme::SfTheme};

/// A panel's glass surface.
pub(super) fn panel(theme: SfTheme) -> Div {
    div()
        .flex()
        .flex_col()
        .min_h_0()
        .rounded(px(22.))
        .bg(theme.glass)
        .border_1()
        .border_color(theme.brd)
        .shadow(theme.panel_shadow())
        .overflow_hidden()
}

/// A small button of a card: the one the card is most for (`primary`), or a quiet one.
pub(super) fn button(
    id: impl Into<SharedString>,
    words: impl Into<SharedString>,
    primary: bool,
    theme: SfTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let name = id.clone();
    let button = div()
        .id(id)
        .named(move || name.to_string())
        .flex_none()
        .h(px(30.))
        .px(px(11.))
        .rounded(px(10.))
        .flex()
        .items_center()
        .text_size(px(12.5))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .child(words.into())
        .on_click(on_click);
    if primary {
        button
            .bg(theme.acc)
            .text_color(theme.on)
            .hover(move |style| style.opacity(0.9))
    } else {
        button
            .border_1()
            .border_color(theme.hair2)
            .text_color(theme.ink)
            .hover(move |style| style.bg(theme.raise))
    }
}

/// Words that act: a quiet link in the accent.
pub(super) fn link(
    id: impl Into<SharedString>,
    words: impl Into<SharedString>,
    theme: SfTheme,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> Stateful<Div> {
    let id: SharedString = id.into();
    let name = id.clone();
    div()
        .id(id)
        .named(move || name.to_string())
        .flex_none()
        .py(px(4.))
        .text_size(px(12.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.act)
        .cursor_pointer()
        .hover(|style| style.opacity(0.8))
        .child(words.into())
        .on_click(on_click)
}

/// A pill that names a state.
pub(super) fn pill(words: impl Into<SharedString>, bg: gpui::Rgba, ink: gpui::Rgba) -> Div {
    div()
        .flex_none()
        .px(px(9.))
        .py(px(2.))
        .rounded_full()
        .bg(bg)
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(ink)
        .whitespace_nowrap()
        .child(words.into())
}

/// Sid's mark beside what he says.
pub(super) fn sid(size: f32, theme: SfTheme) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .mt(px(2.))
        .child(mark(size, theme.ink))
}
