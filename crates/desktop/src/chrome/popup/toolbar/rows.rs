//! The rows of the toolbar's menus, drawn as the canvas draws the rows of its browser menu: 34
//! high, the icon in a column of 16, the label, then what is on the row's right (a key to press,
//! an arrow to a panel that opens beside it).

use design_tokens::popup as measure;
use gpui::{Context, Div, SharedString, Stateful, div, prelude::*, px, rgb};

use super::Popup;
use crate::{chrome::popup::look, icons::icon, lively::Palette, window::BrowserWindow};

pub(super) use look::{actionable, keys};

pub(super) fn menu_row(
    id: impl Into<gpui::ElementId>,
    glyph: &'static str,
    label: impl Into<SharedString>,
    palette: Palette,
) -> Stateful<Div> {
    look::frame(id)
        .child(look::glyph(glyph, measure::ICON, palette))
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
}

/// A row that opens a panel of the toolbar beside the menu.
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

/// The arrow at the end of a row that opens something beside the menu.
pub(super) fn chevron(palette: Palette) -> impl IntoElement {
    div()
        .flex_none()
        .child(icon("menu-chevron", 12., palette.subtle))
}

/// What a row's key is, or what it holds, at its right: 12 on the third ink.
pub(super) fn hint(label: &'static str, palette: Palette) -> Div {
    div()
        .flex_none()
        .text_size(px(12.))
        .text_color(rgb(palette.subtle))
        .child(label)
}

/// A row that cannot be used now: the same row, fainter.
pub(super) fn unavailable(row: Stateful<Div>) -> Stateful<Div> {
    row.opacity(0.48)
}
