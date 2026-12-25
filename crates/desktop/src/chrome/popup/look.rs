//! How the browser's popups look, as the Astryx canvas draws its menus (`.pop` of the Browser
//! board): a white card on a hairline ring and two soft shadows with no tip pointing at its
//! button, rows 34 high with their icons in a column of 16, a hairline between groups.
//!
//! Every popup takes its frame, its corners and its rows from here, so that a measure the canvas
//! gives one it gives all.
//!
//! A card that stands over the page (`lifted_over_page`) cannot show its ring: the page's view is
//! above all that the window draws outside the cut where the card is (`cut`). It draws a line just
//! inside its own edge instead (`page_edge`). The shadows that fall on the page are under it too: on
//! Windows they are drawn over it again (`window/shade.rs`).

use std::time::Duration;

use design_tokens::{Layer, Tokens, motion, popup as measure, shadow};
use gpui::{
    Animation, AnimationExt as _, AnyElement, BoxShadow, Div, ElementId, FontWeight, Rgba,
    SharedString, Stateful, div, prelude::*, px, rgb, rgba,
};

use super::Popup;
use crate::{icons::icon, lively::Palette, viewport::ViewportState};

/// How round the card of `popup` is, which the cut in the page behind it follows: the canvas
/// gives a list 14, the browser menu and a dialog 16, a panel of the toolbar 18, and the cards
/// that hang from the profile and from the tabs 20.
pub(crate) fn corner(popup: Popup) -> f32 {
    match popup {
        Popup::Profile | Popup::TabSearch => measure::PROFILE_RADIUS,
        Popup::Extensions
        | Popup::Shields
        | Popup::Proxy
        | Popup::Downloads
        | Popup::Bookmarks
        | Popup::History => measure::PANEL_RADIUS,
        Popup::More => measure::BROWSER_RADIUS,
        _ if popup.at_pointer() || popup.toolbar_menu() => measure::MENU_RADIUS,
        _ => measure::BROWSER_RADIUS,
    }
}

/// The layers of the ring and the shadows round the card of `popup`, the ring first: the canvas
/// gives the cards that hang from the toolbar's buttons and the profile a deeper shadow than a
/// list, and the tabs the deepest.
fn layers(popup: Popup, tokens: Tokens) -> &'static [Layer] {
    match popup {
        Popup::TabSearch => tokens.dialog_edge,
        Popup::Profile
        | Popup::Extensions
        | Popup::Shields
        | Popup::Proxy
        | Popup::Downloads
        | Popup::Bookmarks
        | Popup::History => tokens.sheet_edge,
        _ => tokens.pop_edge,
    }
}

/// The ring and the shadows round the card of `popup`.
pub(crate) fn edge(popup: Popup, tokens: Tokens) -> Vec<BoxShadow> {
    shadow(layers(popup, tokens))
}

/// The shadows round the card of `popup` without its ring, for a card that stands over the page:
/// the ring is a line outside the card, which the page's view covers, and the card draws its own
/// inside (`page_edge`).
pub(crate) fn shadows_over_page(popup: Popup, tokens: Tokens) -> Vec<BoxShadow> {
    shadow(&layers(popup, tokens)[1..])
}

/// What cuts the page open for the card of `popup`: the first thing in a card that stands over it
/// (`lifted_over_page`).
pub(crate) fn cut(viewport: &ViewportState, popup: Popup, palette: Palette) -> AnyElement {
    let shadows = shadows_over_page(popup, Tokens::of(palette.dark));
    viewport
        .capture_overlay(corner(popup) as i32, &shadows)
        .into_any_element()
}

/// The line a card that stands over the page draws just inside its own edge, `corner` round. The
/// page's view is cut open where the card is, and covers all that the window draws beyond the cut,
/// the card's ring among it: a white card on a white page would have no line round it. This one
/// takes no room and no press; it paints over the card's content.
pub(crate) fn page_edge(corner: f32, palette: Palette) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(px(corner))
        .border_1()
        .border_color(Tokens::of(palette.dark).overlay_edge)
        .debug_selector(|| "popup-edge".into())
}

/// What a key combination is called here: the Mac's, or the one a PC has.
pub(crate) fn keys(mac: &'static str, other: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        mac
    } else {
        other
    }
}

/// The ring a field takes before it has the focus, a little stronger than a control's.
pub(crate) fn field_ring(dark: bool) -> Rgba {
    if dark {
        Rgba {
            r: 0xE1 as f32 / 255.,
            g: 0xEB as f32 / 255.,
            b: 0xF5 as f32 / 255.,
            a: 0.207,
        }
    } else {
        Rgba {
            r: 0x05 as f32 / 255.,
            g: 0x36 as f32 / 255.,
            b: 0x59 as f32 / 255.,
            a: 0.18,
        }
    }
}

pub(crate) fn menu_body(palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .p(measure::PAD)
        .text_color(rgb(palette.ink))
}

/// The hairline between the groups of a menu.
pub(crate) fn separator(palette: Palette) -> Div {
    div()
        .flex_none()
        .h(px(1.))
        .mx(measure::SEPARATOR_MARGIN_X)
        .my(measure::SEPARATOR_MARGIN_Y)
        .bg(Tokens::of(palette.dark).hairline_card)
}

/// What a menu or a dialog is called, over its rows: 12 on 16, semibold, in the second ink.
pub(crate) fn title(text: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .flex_none()
        .px(measure::TITLE_PAD_X)
        .py(measure::TITLE_PAD_Y)
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette.muted))
        .child(div().min_w_0().truncate().child(text.into()))
}

pub(crate) fn body(text: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .flex()
        .flex_col()
        .p(measure::PAD)
        .text_color(rgb(palette.ink))
        // Room for the button that closes a dialog, at its top right.
        .child(title(text, palette).pr(px(34.)))
}

pub(crate) fn detail(text: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .px(px(10.))
        .py(px(5.))
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(rgb(palette.muted))
        .child(text.into())
}

pub(crate) fn scroll(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .max_h(px(198.))
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
}

/// An icon in the column of 16 a row keeps for it, in the ink of icons.
pub(crate) fn glyph(name: &'static str, size: f32, palette: Palette) -> Div {
    div()
        .flex_none()
        .w(measure::ICON_COLUMN)
        .flex()
        .items_center()
        .justify_center()
        .child(icon(name, size, palette.icon))
}

/// A row of a menu: 34 high, 10 at its sides and between its parts, 8 round, the text 14 on 20.
/// It has nothing to press yet; [`actionable`] gives it what a row that does something has.
pub(crate) fn frame(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .h(measure::ROW_HEIGHT)
        .flex_none()
        .flex()
        .items_center()
        .gap(measure::ROW_GAP)
        .px(measure::ROW_PAD_X)
        .rounded(measure::ROW_RADIUS)
        .text_size(px(14.))
        .line_height(px(20.))
}

/// A row that does something: the pointer's cursor, and under it the wash a ghost control takes.
pub(crate) fn actionable(row: Stateful<Div>, palette: Palette) -> Stateful<Div> {
    let wash = Tokens::of(palette.dark).hover_ghost;
    row.cursor_pointer().hover(move |style| style.bg(wash))
}

/// The row of a list that does something: an icon, and what it does.
pub(crate) fn row(
    id: impl Into<ElementId>,
    name: &'static str,
    label: impl Into<SharedString>,
    palette: Palette,
) -> Stateful<Div> {
    icon_row(
        id,
        icon(name, measure::ICON + 1., palette.icon),
        label,
        palette,
    )
}

pub(crate) fn icon_row(
    id: impl Into<ElementId>,
    icon: impl IntoElement,
    label: impl Into<SharedString>,
    palette: Palette,
) -> Stateful<Div> {
    actionable(frame(id), palette)
        .child(
            div()
                .flex_none()
                .w(measure::ICON_COLUMN)
                .flex()
                .items_center()
                .justify_center()
                .child(icon),
        )
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
}

/// The button that closes a dialog, at its top right: 28 square with 8 round corners, its cross
/// in the ink of icons, and the wash of a ghost control under the pointer.
pub(crate) fn close_button(palette: Palette) -> Stateful<Div> {
    actionable(
        div()
            .id("close-popup")
            .flex_none()
            .size(px(28.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(8.)),
        palette,
    )
    .child(icon("menu-close", 13., palette.icon))
}

/// The ground of the row of the tab the window is on, in the list of tabs: a faint ink.
pub(crate) fn current_fill(dark: bool) -> Rgba {
    if dark {
        Tokens::of(true).fill_chip
    } else {
        rgba(0x15110C0A)
    }
}

/// A card on its shadow. A box that scrolls cuts off what is drawn outside it, a shadow among it:
/// so the shadow is drawn under the box, as big as the card, and the card itself draws none. The
/// card scrolls where it is taller than `room`.
pub(crate) fn lifted(
    popup: Popup,
    palette: Palette,
    room: Option<f32>,
    card: impl IntoIterator<Item = AnyElement>,
) -> Div {
    lift(popup, palette, room, false, card)
}

/// A card on its shadow that stands over the page, whose view is cut open where `card` has the
/// cut ([`cut`]). What the window draws outside the cut is under the page, so the card's ring is
/// not seen: the card draws its edge inside the cut instead (`page_edge`), on top, where the content
/// that scrolls does not carry it off. The shadows are seen where the page does not cover them, and
/// on Windows on the page too (`window/shade.rs`).
pub(crate) fn lifted_over_page(
    popup: Popup,
    palette: Palette,
    room: Option<f32>,
    card: impl IntoIterator<Item = AnyElement>,
) -> Div {
    lift(popup, palette, room, true, card)
}

fn lift(
    popup: Popup,
    palette: Palette,
    room: Option<f32>,
    over_page: bool,
    card: impl IntoIterator<Item = AnyElement>,
) -> Div {
    let tokens = Tokens::of(palette.dark);
    let enter = if crate::chrome::motion::reduced() {
        1
    } else {
        measure::ENTER_MS
    };
    let arrive = move || Animation::new(Duration::from_millis(enter)).with_easing(motion::ease);
    div()
        .relative()
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(corner(popup)))
                .shadow(if over_page {
                    shadows_over_page(popup, tokens)
                } else {
                    edge(popup, tokens)
                })
                .with_animation("popup-shadow-enter", arrive(), |shadow, t| {
                    shadow.opacity(t)
                }),
        )
        .child(
            div()
                .id("popup-scroll")
                .relative()
                .when_some(room, |scroll, room| {
                    scroll.max_h(px(room)).overflow_y_scroll()
                })
                .children(card),
        )
        // Last, so that it is painted over the card, and outside the box that scrolls, so that it
        // stays at the card's edge.
        .when(over_page, |lifted| {
            lifted.child(page_edge(corner(popup), palette).with_animation(
                "popup-edge-enter",
                arrive(),
                |line, t| line.opacity(t),
            ))
        })
}

#[cfg(test)]
mod tests;
