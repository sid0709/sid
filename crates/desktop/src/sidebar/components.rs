use gpui::{Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use crate::{icons::icon, lively::Palette};

pub(super) const TASK: &str =
    "Find the cheapest nonstop flight from Seoul to Lisbon in March, and keep the page open.";

pub(super) fn bubble(message: &'static str, palette: Palette) -> Div {
    div()
        .ml(px(30.))
        .px(px(14.))
        .py(px(10.))
        .bg(rgb(palette.wash))
        .rounded(px(18.))
        .rounded_br(px(6.))
        .text_size(px(14.))
        .line_height(px(20.3))
        .child(message)
}

pub(super) fn glyph_button(
    id: &'static str,
    glyph: &'static str,
    diameter: f32,
    size: f32,
    palette: Palette,
    selected: bool,
) -> Stateful<Div> {
    let button = div()
        .id(id)
        .flex_none()
        .size(px(diameter))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(diameter / 2.))
        .hover(|s| s.bg(rgb(palette.wash)))
        .child(icon(glyph, size, palette.muted));
    if selected {
        button.bg(rgb(palette.line))
    } else {
        button
    }
}

pub(super) fn site_mark(letter: &'static str, background: u32, size: f32) -> Div {
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px((size * 0.29).round()))
        .bg(rgb(background))
        .text_color(rgb(0xffffff))
        .text_size(px((size * 0.47).max(8.)))
        .font_weight(FontWeight::EXTRA_BOLD)
        .child(letter)
}

pub(super) fn site_chip(letter: &'static str, site: &'static str, palette: Palette) -> Div {
    div()
        .h(px(24.))
        .flex()
        .items_center()
        .gap(px(6.))
        .pl(px(5.))
        .pr(px(9.))
        .rounded(px(12.))
        .border_1()
        .border_color(rgb(palette.line))
        .bg(rgb(palette.canvas))
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .child(site_mark(letter, 0x3c7bea, 14.))
        .child(site)
}

pub(super) fn status(label: &'static str, glyph: &'static str, background: u32, ink: u32) -> Div {
    div()
        .h(px(22.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(4.))
        .rounded(px(11.))
        .bg(rgb(background))
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(ink))
        .child(icon(glyph, 14., ink))
        .child(label)
}

pub(super) fn fold(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    detail: &'static str,
    expanded: bool,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .h(px(40.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(10.))
        .hover(|s| s.bg(rgb(palette.wash)))
        .child(icon(glyph, 15., palette.muted))
        .child(
            div()
                .text_size(px(13.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(label),
        )
        .child(
            div()
                .text_size(px(12.))
                .text_color(rgb(palette.muted))
                .child(detail),
        )
        .child(div().flex_1())
        .child(icon(
            if expanded { "down" } else { "next" },
            11.,
            palette.muted,
        ))
}

pub(super) fn rule(palette: Palette) -> Div {
    div().w_full().h(px(1.)).flex_none().bg(rgb(palette.line))
}

pub(super) fn popover(palette: Palette) -> Div {
    div()
        .bg(rgb(palette.surface))
        .border_1()
        .border_color(rgb(palette.line))
        .rounded(px(16.))
        .shadow(palette.panel_lift())
}
