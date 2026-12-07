use super::Popup;
use crate::{chrome::accent, icons::icon, lively::Palette, window::BrowserWindow};
use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb, rgba};

pub(super) fn section(title: &'static str, palette: Palette, content: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .pl(px(8.))
                .text_size(px(11.))
                .line_height(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(palette.muted))
                .child(title),
        )
        .child(
            content
                .rounded(px(18.))
                .bg(rgb(if palette.dark {
                    0x232327
                } else {
                    palette.canvas
                }))
                .p(px(4.)),
        )
}

pub(super) fn menu_row(
    id: impl Into<gpui::ElementId>,
    glyph: &'static str,
    label: impl Into<gpui::SharedString>,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(30.))
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(9.))
        .rounded(px(10.))
        .text_size(px(13.))
        .child(icon(glyph, 16., palette.muted))
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
}

pub(super) fn actionable(row: Stateful<Div>, palette: Palette) -> Stateful<Div> {
    row.cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
}

pub(super) fn popup_row(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    popup: Popup,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    actionable(menu_row(id, glyph, label, palette), palette)
        .child(chevron(palette))
        .on_click(super::listen(cx, move |view, _, window, cx| {
            view.toggle_popup(popup, window, cx)
        }))
}

pub(super) fn chevron(palette: Palette) -> impl IntoElement {
    icon("next", 10., palette.subtle)
}

pub(super) fn hint(label: &'static str, palette: Palette) -> Div {
    div()
        .flex_none()
        .text_size(px(11.))
        .text_color(rgb(palette.subtle))
        .child(label)
}

pub(super) fn tile(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    palette: Palette,
) -> Stateful<Div> {
    let tint = accent(palette);
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .h(px(62.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .border_1()
        .border_color(rgba((tint << 8) | 0x55))
        .rounded(px(17.))
        .text_color(rgb(tint))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(icon(glyph, 22., tint))
        .child(div().max_w_full().truncate().child(label))
}

pub(super) fn footer_button(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    palette: Palette,
) -> Stateful<Div> {
    let tint = accent(palette);
    div()
        .id(id)
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(8.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(tint))
        .child(icon(glyph, 15., tint))
        .child(label)
}
