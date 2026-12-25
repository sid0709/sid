//! The dialog that makes a bookmark folder: a card in the middle of the page's area that names
//! the folder and says where it goes (at the top of the bookmarks, or inside the folder whose
//! menu asked), with Cancel and Create. Enter creates and Escape closes, as in every field of a
//! popup (`window/navigation.rs`); Create waits until the folder has a name.

use std::time::Duration;

use browser_core::Bookmark;
use design_tokens::Tokens;
use gpui::{
    Animation, AnimationExt as _, Context, Focusable as _, FontWeight, SharedString, Window, div,
    prelude::*, px, rgb,
};

use crate::{
    controls::{self, Tones, faded},
    icons::icon,
    lively::Palette,
    locale::{phrase, t},
    toolbar::round_button,
    window::BrowserWindow,
};

/// The card's width where the page leaves room for it, and its corners.
const WIDTH: f32 = 380.;
const RADIUS: f32 = 16.;

/// Where the card goes in `area` (left, top, width, height, in the window's points: the page's
/// area, or the window's before the page has one): centered across, a little way down, and
/// never wider than the area leaves room for. Gives its left edge, its top edge and its width.
pub(crate) fn placement(area: (f32, f32, f32, f32)) -> (f32, f32, f32) {
    let (x, y, width, height) = area;
    let card = WIDTH.min(width - 24.).max(220.);
    let left = x + ((width - card) / 2.).max(12.);
    let top = y + (height * 0.18).clamp(16., 140.);
    (left, top, card)
}

/// Where the folder will be made, in words.
pub(crate) fn location(bookmarks: &[Bookmark], parent: Option<usize>) -> String {
    match parent.and_then(|index| bookmarks.get(index)) {
        Some(Bookmark::Folder { title, .. }) => phrase("Inside “{}”", &[title]),
        _ => t("At the top of your bookmarks").to_owned(),
    }
}

/// The dialog over the page, with the cutout that lets it show there.
pub(crate) fn overlay(
    browser: &BrowserWindow,
    parent: Option<usize>,
    window_size: (f32, f32),
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let area = browser
        .viewport
        .bounds()
        .map_or((0., 0., window_size.0, window_size.1), |page| {
            (
                page.x as f32,
                page.y as f32,
                page.width as f32,
                page.height as f32,
            )
        });
    let (left, top, width) = placement(area);
    div()
        .absolute()
        .left(px(left))
        .top(px(top))
        .w(px(width))
        .child(
            browser
                .viewport
                .capture_overlay(RADIUS as i32, &palette.panel_lift()),
        )
        .child(card(browser, parent, palette, window, cx))
}

fn card(
    browser: &BrowserWindow,
    parent: Option<usize>,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let tones = Tones::of(palette);
    let input = browser.popup_input.read(cx);
    let named = !input.text().trim().is_empty();
    let focus = input.focus_handle(cx);
    let heading = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .flex_none()
                .size(px(36.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .justify_center()
                .bg(faded(tones.accent, if tones.dark { 0x33 } else { 0x1f }))
                .child(icon("folder", 17., tones.accent)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(16.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(tones.ink))
                        .child(t("New Folder")),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.5))
                        .line_height(px(16.))
                        .text_color(rgb(tones.ink_secondary))
                        .child(SharedString::from(location(
                            &browser.profile.bookmarks,
                            parent,
                        ))),
                ),
        )
        .child(
            round_button("close-popup", 26., palette, true)
                .child(icon("close", 12., palette.muted))
                .on_click(cx.listener(|view, _, window, cx| view.close_popup(window, cx))),
        );
    let field = controls::field(focus.is_focused(window), tones)
        .id("folder-name")
        .cursor_text()
        .child(browser.popup_input.clone())
        .on_click(move |_, window, _| window.focus(&focus));
    let footer = div()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.))
        .px(px(20.))
        .py(px(14.))
        .child(
            controls::pill("cancel-folder", t("Cancel"), false, true, tones)
                .on_click(cx.listener(|view, _, window, cx| view.close_popup(window, cx))),
        )
        .child(
            controls::pill("create-folder", t("Create"), true, named, tones).when(named, |pill| {
                pill.on_click(cx.listener(|view, _, window, cx| view.submit_popup(window, cx)))
            }),
        );
    div()
        .id("folder-dialog")
        .occlude()
        .flex()
        .flex_col()
        .rounded(px(RADIUS))
        // The border is inside the cut, which takes in all of the card: over the page it is the
        // card's whole edge, so it is the line a card over the page draws (`look::page_edge`).
        .border_1()
        .border_color(Tokens::of(palette.dark).overlay_edge)
        .bg(rgb(tones.raised))
        .shadow(palette.panel_lift())
        .text_color(rgb(tones.ink))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(16.))
                .px(px(20.))
                .pt(px(18.))
                .pb(px(16.))
                .child(heading)
                .child(field),
        )
        .child(controls::divider(tones))
        .child(footer)
        .with_animation(
            "folder-dialog-enter",
            Animation::new(Duration::from_millis(140)).with_easing(|t| 1. - (1. - t).powi(3)),
            |card, t| card.opacity(t),
        )
}

#[cfg(test)]
mod tests {
    use browser_core::{Bookmark, Link};

    use super::{location, placement};

    #[test]
    fn the_card_sits_across_the_middle_of_the_page_and_fits_a_narrow_one() {
        // A page 1000 wide from x 200, 700 high from y 90.
        let (left, top, width) = placement((200., 90., 1000., 700.));
        assert_eq!(width, 380.);
        assert_eq!(left, 200. + (1000. - 380.) / 2.);
        assert_eq!(top, 90. + 126.);
        // A narrow page: the card keeps 12 points at each side.
        let (left, _, width) = placement((0., 0., 300., 500.));
        assert_eq!(width, 276.);
        assert_eq!(left, 12.);
        // A short page: the card is not pushed far down.
        let (_, top, _) = placement((0., 50., 800., 60.));
        assert_eq!(top, 66.);
    }

    #[test]
    fn the_dialog_says_where_the_folder_goes() {
        let bookmarks = vec![
            Bookmark::Page(Link::new(
                String::from("Docs"),
                String::from("https://docs.example/"),
            )),
            Bookmark::Folder {
                title: "Work".into(),
                pages: Vec::new(),
                folders: Vec::new(),
            },
        ];
        assert_eq!(location(&bookmarks, Some(1)), "Inside “Work”");
        // No folder asked, a page's place, or a folder that went meanwhile: the top.
        for parent in [None, Some(0), Some(9)] {
            assert_eq!(location(&bookmarks, parent), "At the top of your bookmarks");
        }
    }
}
