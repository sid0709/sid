//! The command bar, which the address opens as the canvas's does (`cmdOpen`): a dialog 640 wide
//! over the window, a field with the page's address in it, selected, and under it where the
//! address can go (`window/suggestions`): the tabs of the workspace and what can be done, or, once
//! something is typed, where that goes and what matches it. The keys that move in it are at its
//! foot.
//!
//! The page is a view of the system's own, which nothing of the window's can be drawn over unless
//! the view is cut open there, and so the canvas's dimming of everything behind the dialog is not
//! drawn: the dialog stands on its own shadows and on a line drawn just inside its edge
//! (`look::page_edge`), over the toolbar and the page alike. Outside the cut the page's view covers
//! what the window draws, so a ring round the dialog would not be seen over the page, nor would the
//! shadows but for Windows, where they are drawn over it again (`window/shade.rs`).

use design_tokens::{Tokens, command, motion, shadow};
use gpui::{
    Animation, AnimationExt as _, AnyElement, BoxShadow, Context, Div, FontWeight, MouseButton,
    MouseDownEvent, MouseMoveEvent, SharedString, Stateful, div, prelude::*, px, rgb,
};

use super::{Popup, look};
use crate::{
    chrome::space_ink,
    icons::{icon, site_icon},
    lively::{self, Palette},
    locale::t,
    window::{
        BrowserWindow,
        suggestions::{Row, Tile},
    },
};

/// Where the dialog goes in a window `width` wide: its left edge and its width. It is the
/// canvas's `min(640px, 100% - 32px)`, in the middle.
pub(crate) fn placement(width: f32) -> (f32, f32) {
    let card = command::WIDTH.min(width - 2. * command::MARGIN).max(1.);
    ((width - card) / 2., card)
}

/// The most the list under the field is tall in a window `height` high: the canvas's
/// `min(440px, 100vh - 230px)`.
pub(crate) fn list_room(height: f32) -> f32 {
    command::LIST_MAX.min(height - command::LIST_ROOM).max(0.)
}

/// The dialog over the window, with the cutout that lets it show over the page.
pub(crate) fn overlay(
    browser: &BrowserWindow,
    window_size: (f32, f32),
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let (left, width) = placement(window_size.0);
    let enter = if crate::chrome::motion::reduced() {
        1
    } else {
        motion::CALM.as_millis() as u64
    };
    div()
        .id("command-bar")
        .absolute()
        .left(px(left))
        .top(px(command::TOP))
        .w(px(width))
        .child(
            browser
                .viewport
                .capture_overlay(command::RADIUS as i32, &lift(palette)),
        )
        .child(card(browser, window_size.1, palette, cx))
        // As the canvas's `drop`: it settles from a little above, out of nothing.
        .with_animation(
            "command-bar-enter",
            Animation::new(std::time::Duration::from_millis(enter)).with_easing(motion::ease),
            |bar, t| bar.top(px(command::TOP - 10. * (1. - t))).opacity(t),
        )
}

/// The shadows the dialog stands on. Its ring would be under the page's view, outside the cut: the
/// line is drawn inside it (`look::page_edge`).
fn lift(palette: Palette) -> Vec<BoxShadow> {
    shadow(&command::edge(&Tokens::of(palette.dark))[1..])
}

fn card(
    browser: &BrowserWindow,
    height: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let tokens = Tokens::of(palette.dark);
    div()
        .id("command-card")
        .occlude()
        .flex()
        .flex_col()
        .rounded(px(command::RADIUS))
        .bg(tokens.card)
        .text_color(tokens.ink)
        .text_size(px(14.))
        .line_height(px(20.))
        .shadow(lift(palette))
        // A press anywhere else closes it, except on the address that opened it, whose click only
        // takes the keys back into the field.
        .on_mouse_down_out(cx.listener(|view, event: &MouseDownEvent, window, cx| {
            if view.popup == Some(Popup::CommandBar)
                && event.button == MouseButton::Left
                && !view.popup_openers.on(Popup::CommandBar, event.position)
            {
                view.close_popup(window, cx);
            }
        }))
        .child(head(browser, palette, cx))
        .child(list(browser, height, palette, cx))
        .child(foot(palette))
        .child(look::page_edge(command::RADIUS, palette))
}

/// The field, with a magnifier before it and the key that closes the bar after it.
fn head(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    use gpui::Focusable as _;

    let tokens = Tokens::of(palette.dark);
    let focus = browser.address.read(cx).focus_handle(cx);
    div()
        .id("command-head")
        .flex_none()
        .h(command::HEAD_HEIGHT)
        .pl(command::HEAD_PAD_LEFT)
        .pr(command::HEAD_PAD_RIGHT)
        .flex()
        .items_center()
        .gap(command::HEAD_GAP)
        .border_b_1()
        .border_color(tokens.hairline)
        // A press on the head, off the field, keeps the keys in the field.
        .on_click(move |_, window, _| window.focus(&focus))
        .child(icon("search", command::SEARCH_ICON, palette.icon))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h(command::FIELD_HEIGHT)
                .flex()
                .items_center()
                .text_size(command::FIELD_TEXT)
                .line_height(command::FIELD_LINE)
                .text_color(tokens.ink)
                .child(browser.address.clone()),
        )
        .child(
            div()
                .flex_none()
                .h(command::KEY_LINE)
                .px(command::KEY_PAD_X - px(1.))
                .flex()
                .items_center()
                .rounded(command::KEY_RADIUS)
                .border_1()
                .border_color(tokens.hairline_card)
                .bg(command::keycap(&tokens))
                .text_size(command::KEY_TEXT)
                .line_height(command::KEY_LINE)
                .text_color(tokens.ink_secondary)
                .child("esc"),
        )
}

/// The rows, each group under its name, scrolled as far as the highlight needs.
fn list(
    browser: &BrowserWindow,
    height: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let tokens = Tokens::of(palette.dark);
    let (values, selected, idle) = browser.suggestion_items();
    let mut rows: Vec<AnyElement> = Vec::with_capacity(values.len() * 2);
    let mut group = None;
    for (index, value) in values.iter().enumerate() {
        let kind = value.group(idle);
        if group != Some(kind) {
            group = Some(kind);
            rows.push(label(kind.label(browser), palette).into_any_element());
        }
        rows.push(
            row(
                browser,
                index,
                value.row(browser),
                selected == Some(index),
                palette,
                cx,
            )
            .into_any_element(),
        );
    }
    div()
        .id("command-list")
        .flex_none()
        .max_h(px(list_room(height)))
        .overflow_y_scroll()
        .track_scroll(&browser.command_scroll)
        .px(command::LIST_PAD_X)
        .pt(command::LIST_PAD_TOP)
        .pb(command::LIST_PAD_BOTTOM)
        .flex()
        .flex_col()
        .text_color(tokens.ink)
        .children(rows)
}

/// A group's name over its rows.
fn label(name: String, palette: Palette) -> Div {
    div()
        .flex_none()
        .px(command::LABEL_PAD_X)
        .pt(command::LABEL_PAD_TOP)
        .pb(command::LABEL_PAD_BOTTOM)
        .text_size(command::LABEL_TEXT)
        .line_height(command::LABEL_LINE)
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(palette.muted))
        .child(SharedString::from(name))
}

/// A row: its tile, its title with the words after it, and its hint. The highlighted one is
/// washed; the pointer moves the highlight, and a press opens the row.
fn row(
    browser: &BrowserWindow,
    index: usize,
    row: Row,
    selected: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    div()
        .id(("command-row", index))
        .flex_none()
        .w_full()
        .h(command::ROW_HEIGHT)
        .px(command::ROW_PAD_X)
        .flex()
        .items_center()
        .gap(command::ROW_GAP)
        .rounded(command::ROW_RADIUS)
        .cursor_pointer()
        .when(selected, |row| row.bg(tokens.fill_hover))
        .on_mouse_move(cx.listener(move |view, _: &MouseMoveEvent, _, cx| {
            view.hover_suggestion(index, cx);
        }))
        .on_click(cx.listener(move |view, _, window, cx| view.open_suggestion(index, window, cx)))
        .child(tile(browser, &row.tile, palette))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_baseline()
                .gap(command::SUB_GAP)
                .overflow_hidden()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_weight(lively::MEDIUM)
                        .child(SharedString::from(row.title)),
                )
                .when(!row.sub.is_empty(), |words| {
                    words.child(
                        div()
                            .flex_none()
                            .text_size(command::SUB_TEXT)
                            .text_color(tokens.ink_secondary)
                            .child(SharedString::from(row.sub)),
                    )
                }),
        )
        .when(!row.hint.is_empty(), |line| {
            line.child(
                div()
                    .flex_none()
                    .text_size(command::HINT_TEXT)
                    .line_height(command::HINT_LINE)
                    .text_color(tokens.ink_secondary)
                    .child(SharedString::from(row.hint)),
            )
        })
}

/// The tile at a row's start: 28 square, 8 round, a faint wash, the icon in the ink.
fn tile(browser: &BrowserWindow, tile: &Tile, palette: Palette) -> Div {
    let tokens = Tokens::of(palette.dark);
    let inside: AnyElement = match tile {
        Tile::Glyph(name, size) => icon(name, *size, palette.ink).into_any_element(),
        Tile::Site(id) => match browser.tabs.iter().find(|tab| tab.id == *id) {
            Some(tab) => match browser.favicon(tab) {
                Some(image) => gpui::img(image)
                    .size(command::FAVICON)
                    .flex_none()
                    .rounded(command::FAVICON_RADIUS)
                    .into_any_element(),
                None => site_icon(&tab.address, 16., palette.icon, palette.dark),
            },
            None => icon("globe", 16., palette.icon).into_any_element(),
        },
        Tile::Space(index) => browser
            .workspace_mark(*index)
            .element(16., space_ink(*index, palette.dark)),
    };
    div()
        .flex_none()
        .size(command::TILE)
        .rounded(command::TILE_RADIUS)
        .flex()
        .items_center()
        .justify_center()
        .bg(tokens.hover_ghost)
        .child(inside)
}

/// The keys that move in the bar, on the foot.
fn foot(palette: Palette) -> impl IntoElement {
    let tokens = Tokens::of(palette.dark);
    div()
        .flex_none()
        .h(command::FOOT_HEIGHT)
        .px(command::FOOT_PAD_X)
        .flex()
        .items_center()
        .gap(command::FOOT_GAP)
        .rounded_b(px(command::RADIUS))
        .border_t_1()
        .border_color(tokens.hairline)
        .bg(command::foot(&tokens))
        .text_size(px(12.))
        .line_height(px(16.))
        .text_color(tokens.ink_secondary)
        .child(t("↑ ↓ to move"))
        .child(t("↵ to open"))
        .child(t("esc to close"))
}

#[cfg(test)]
mod tests {
    use super::{list_room, placement};

    #[test]
    fn the_dialog_is_640_wide_in_the_middle_and_keeps_16_from_a_narrow_window() {
        assert_eq!(placement(1200.), (280., 640.));
        assert_eq!(placement(672.), (16., 640.));
        assert_eq!(placement(400.), (16., 368.));
    }

    #[test]
    fn the_list_is_440_high_at_most_and_leaves_230_under_a_short_window() {
        assert_eq!(list_room(900.), 440.);
        assert_eq!(list_room(670.), 440.);
        assert_eq!(list_room(600.), 370.);
        assert_eq!(list_room(100.), 0.);
    }
}
