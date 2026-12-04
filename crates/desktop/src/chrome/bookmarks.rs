mod menus;

pub(super) use menus::{destinations, folder, history, manager};

use browser_core::{Bookmark, BookmarkBar};
use gpui::{Context, FontWeight, MouseButton, SharedString, div, prelude::*, px, rgb};

use crate::{
    icons::{icon, site_icon},
    lively::Palette,
    window::BrowserWindow,
};

use super::popup::Popup;

pub(crate) fn bar(
    browser: &BrowserWindow,
    vertical: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Option<impl IntoElement> {
    let shown = match browser.profile.bookmark_bar {
        BookmarkBar::Always => true,
        BookmarkBar::StartPage => browser.shows_start_page(),
        BookmarkBar::Hidden => false,
    };
    shown.then(|| {
        div()
            .id("bookmark-bar")
            .h(px(38.))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(6.))
            .pl(px(if vertical { 10. } else { 14. }))
            .pr(px(14.))
            .overflow_x_scroll()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                    view.show_context(Popup::BookmarkBar, event.position, window, cx);
                }),
            )
            .when(browser.profile.bookmarks.is_empty(), |bar| {
                bar.text_size(px(12.)).text_color(rgb(palette.muted)).child(
                    if browser.kind.is_private() {
                        "Bookmark a page with ⌘D or the star in the address, and it shows here"
                    } else {
                        "Use the star in the address bar to bookmark a page"
                    },
                )
            })
            .children(
                browser
                    .profile
                    .bookmarks
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        let (title, glyph) = match item {
                            Bookmark::Page(page) => (
                                &page.title,
                                site_icon(&page.url, 14., palette.muted, palette.dark),
                            ),
                            Bookmark::Folder { title, .. } => {
                                (title, icon("folder", 14., palette.muted).into_any_element())
                            }
                        };
                        let url = match item {
                            Bookmark::Page(page) => Some(page.url.clone()),
                            Bookmark::Folder { .. } => None,
                        };
                        let folder = url.is_none();
                        div()
                            .id(("bookmark-chip", index))
                            .h(px(28.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .gap(px(7.))
                            .pl(px(8.))
                            .pr(px(12.))
                            .max_w(px(196.))
                            .rounded_full()
                            .border_1()
                            .border_color(rgb(palette.line))
                            .bg(rgb(palette.plate))
                            .cursor_pointer()
                            .hover(move |style| {
                                style
                                    .border_color(rgb(palette.subtle))
                                    .shadow(vec![super::shadow(1., 3., 0x00000066)])
                            })
                            .child(glyph)
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(SharedString::from(title.clone())),
                            )
                            .when(folder, |chip| chip.child(icon("down", 10., palette.muted)))
                            .on_click(cx.listener(
                                move |view, event: &gpui::ClickEvent, window, cx| match &url {
                                    Some(url) => view.open_url(
                                        url.clone(),
                                        event.modifiers().platform || event.modifiers().control,
                                        window,
                                        cx,
                                    ),
                                    None => view.toggle_popup(Popup::Folder(index), window, cx),
                                },
                            ))
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(
                                    move |view, event: &gpui::MouseDownEvent, window, cx| {
                                        cx.stop_propagation();
                                        view.show_context(
                                            Popup::BookmarkItem(index, None),
                                            event.position,
                                            window,
                                            cx,
                                        );
                                    },
                                ),
                            )
                    }),
            )
    })
}
