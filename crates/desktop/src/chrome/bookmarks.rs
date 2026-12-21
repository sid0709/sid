mod menus;

pub(super) use menus::{destinations, folder, history, manager};

use browser_core::{Bookmark, BookmarkBar};
use design_tokens::{Fills, Tokens, shadow};
use gpui::{Context, Div, FontWeight, MouseButton, SharedString, Stateful, div, prelude::*, px};

use crate::{icons::icon, lively::Palette, locale::t, window::BrowserWindow};

use super::popup::Popup;

/// Whether the bar of bookmarks is shown: always, or only on the start page, or never.
pub(crate) fn shown(browser: &BrowserWindow) -> bool {
    match browser.profile.bookmark_bar {
        BookmarkBar::Always => true,
        BookmarkBar::StartPage => browser.shows_start_page(),
        BookmarkBar::Hidden => false,
    }
}

/// The bookmarks as the canvas draws them under the toolbar: a row 32 px tall of chips, each a
/// small tile of the site's icon and its name, and the button for all of them at the end.
pub(crate) fn bar(
    browser: &BrowserWindow,
    vertical: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Option<impl IntoElement> {
    shown(browser).then(|| {
        div()
            .id("bookmark-bar")
            .h(px(32.))
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(2.))
            .pl(px(if vertical { 10. } else { 14. }))
            .pr(px(12.))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|view, event: &gpui::MouseDownEvent, window, cx| {
                    view.show_context(Popup::BookmarkBar, event.position, window, cx);
                }),
            )
            .child(chips(browser, palette, cx).flex_1())
            .child(all_button(true, true, palette, cx))
    })
}

/// The chips of the bookmarks, in a strip that scrolls.
pub(crate) fn chips(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    div()
        .id("bookmark-chips")
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(2.))
        .overflow_x_scroll()
        .when(browser.profile.bookmarks.is_empty(), |chips| {
            chips
                .text_size(px(12.))
                .text_color(gpui::rgb(palette.muted))
                .child(if browser.kind.is_private() {
                    "Bookmark a page with ⌘D or the star in the address, and it shows here"
                } else {
                    "Use the star in the address bar to bookmark a page"
                })
        })
        .children({
            // The bookmark of the page in front is the chip that is lifted, as the canvas draws it.
            let current = browser.tabs.active().map(|tab| tab.address.as_str());
            browser
                .profile
                .bookmarks
                .iter()
                .enumerate()
                .map(move |(index, item)| {
                    let chosen = matches!(
                        item,
                        Bookmark::Page(page) if current == Some(page.url.as_str())
                    );
                    chip(browser, index, item, chosen, palette, cx)
                })
        })
}

/// The button for all the bookmarks, which opens their page. `labelled` is whether it names
/// itself: a window too narrow for that shows only the icon. `on_bar` is whether it ends the bar
/// under the toolbar, where the canvas draws it 28 px tall with 6 px corners and a 15 px icon; in
/// the row beside the sidebar it is 30 tall with 9 px corners.
pub(crate) fn all_button(
    labelled: bool,
    on_bar: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    div()
        .id("all-bookmarks")
        .h(px(if on_bar { 28. } else { 30. }))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .pl(px(8.))
        .pr(px(if labelled { 10. } else { 8. }))
        .rounded(px(if on_bar { 6. } else { 9. }))
        .text_size(px(13.))
        .line_height(px(if on_bar { 20. } else { 18. }))
        .font_weight(FontWeight::MEDIUM)
        .text_color(gpui::rgb(palette.icon))
        .cursor_pointer()
        .hover(move |style| style.bg(fills.ghost))
        .child(icon(
            "bookmark",
            if on_bar { 15. } else { 16. },
            palette.icon,
        ))
        .when(labelled, |button| button.child(t("All bookmarks")))
        .on_click(cx.listener(|view, _, window, cx| {
            view.open_builtin("sid://settings/bookmarks", window, cx)
        }))
}

fn chip(
    browser: &BrowserWindow,
    index: usize,
    item: &Bookmark,
    chosen: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let (fills, tokens) = (Fills::of(palette.dark), Tokens::of(palette.dark));
    let (title, glyph) = match item {
        Bookmark::Page(page) => (
            &page.title,
            browser.bookmark_icon(&page.url, 16., palette.icon, palette.dark),
        ),
        Bookmark::Folder { title, .. } => {
            (title, icon("folder", 15., palette.icon).into_any_element())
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
        .gap(px(6.))
        .pl(px(if folder { 7. } else { 6. }))
        .pr(px(if folder { 6. } else { 10. }))
        .max_w(px(168.))
        .rounded(px(8.))
        .text_size(px(13.))
        .line_height(px(18.))
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .when(chosen, |chip| {
            chip.bg(tokens.card).shadow(shadow(tokens.shadow_chip))
        })
        .when(!chosen, |chip| {
            chip.hover(move |style| style.bg(fills.bookmark_hover))
        })
        .child(glyph)
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(SharedString::from(title.clone())),
        )
        .when(folder, |chip| {
            chip.child(icon("tab-actions", 12., palette.subtle))
        })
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
            cx.listener(move |view, event: &gpui::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                view.show_context(Popup::BookmarkItem(index, None), event.position, window, cx);
            }),
        )
}
