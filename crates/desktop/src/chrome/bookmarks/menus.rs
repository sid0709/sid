use crate::{
    chrome::popup::{self, Popup},
    icons::site_icon,
    lively::Palette,
    window::BrowserWindow,
};
use browser_core::{Bookmark, Link};
use gpui::{Context, Div, MouseButton, div, prelude::*, px, rgb};

pub(crate) fn manager(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let rows = browser
        .profile
        .bookmarks
        .iter()
        .enumerate()
        .map(|(index, item)| match item {
            Bookmark::Page(page) => {
                link_row(page, Some((index, None)), palette, cx, index).into_any_element()
            }
            Bookmark::Folder { title, .. } => {
                popup::row(("bookmark-folder", index), "folder", title.clone(), palette)
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.toggle_popup(Popup::Folder(index), window, cx)
                    }))
                    .on_mouse_up(
                        MouseButton::Right,
                        cx.listener(move |view, event: &gpui::MouseUpEvent, window, cx| {
                            view.show_context(
                                Popup::BookmarkItem(index, None),
                                event.position,
                                window,
                                cx,
                            );
                        }),
                    )
                    .into_any_element()
            }
        });
    popup::body("Bookmarks", palette)
        .child(popup::scroll("bookmark-list").children(rows))
        .child(
            popup::row("new-folder", "plus", "New Folder…", palette).on_click(cx.listener(
                |view, _, window, cx| view.begin_input(Popup::AddFolder, "", window, cx),
            )),
        )
}

pub(crate) fn folder(
    browser: &BrowserWindow,
    index: usize,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let Some(Bookmark::Folder { title, pages }) = browser.profile.bookmarks.get(index) else {
        return popup::body("Bookmarks", palette);
    };
    popup::body(title.clone(), palette)
        .child(
            popup::scroll("folder-bookmarks").children(
                pages
                    .iter()
                    .enumerate()
                    .map(|(i, page)| link_row(page, Some((index, Some(i))), palette, cx, i)),
            ),
        )
        .child(
            popup::row(
                "add-folder-bookmark",
                "plus",
                "Bookmark Current Page Here",
                palette,
            )
            .on_click(cx.listener(move |view, _, _, cx| view.bookmark_into_folder(index, cx))),
        )
        .child(
            popup::row("all-bookmarks", "bookmark", "All Bookmarks", palette).on_click(
                cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Bookmarks, window, cx)),
            ),
        )
}

pub(crate) fn history(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    popup::body("History", palette)
        .when(browser.profile.history.is_empty(), |body| {
            body.child(
                div()
                    .px(px(10.))
                    .text_size(px(12.))
                    .text_color(rgb(palette.muted))
                    .child("Pages you visit appear here"),
            )
        })
        .child(
            popup::scroll("browser-history").children(
                browser
                    .profile
                    .history
                    .iter()
                    .enumerate()
                    .map(|(i, page)| link_row(page, None, palette, cx, i)),
            ),
        )
}

fn link_row(
    page: &Link,
    bookmark: Option<(usize, Option<usize>)>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
    index: usize,
) -> impl IntoElement {
    let url = page.url.clone();
    popup::icon_row(
        ("saved-link", index),
        site_icon(&page.url, 15., palette.muted, palette.dark),
        page.title.clone(),
        palette,
    )
    .on_click(
        cx.listener(move |view, event: &gpui::ClickEvent, window, cx| {
            view.open_url(
                url.clone(),
                event.modifiers().platform || event.modifiers().control,
                window,
                cx,
            );
        }),
    )
    .when_some(bookmark, |row, (index, child)| {
        row.on_mouse_up(
            MouseButton::Right,
            cx.listener(move |view, event: &gpui::MouseUpEvent, window, cx| {
                view.show_context(
                    Popup::BookmarkItem(index, child),
                    event.position,
                    window,
                    cx,
                );
            }),
        )
    })
}

pub(crate) fn item(
    browser: &BrowserWindow,
    index: usize,
    child: Option<usize>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let title = bookmark_title(browser, index, child);
    let pages: Vec<_> = match browser.profile.bookmarks.get(index) {
        Some(Bookmark::Page(page)) => vec![page.url.clone()],
        Some(Bookmark::Folder { pages, .. }) => match child {
            Some(index) => pages
                .get(index)
                .map(|page| vec![page.url.clone()])
                .unwrap_or_default(),
            None => pages.iter().map(|page| page.url.clone()).collect(),
        },
        None => Vec::new(),
    };
    let folder = child.is_none()
        && matches!(
            browser.profile.bookmarks.get(index),
            Some(Bookmark::Folder { .. })
        );
    let can_move = !folder;
    let copy_url = (!folder).then(|| pages.first().cloned()).flatten();
    popup::menu_body(palette)
        .when(!pages.is_empty(), |menu| {
            let label = if folder {
                format!("Open All ({})", pages.len())
            } else {
                "Open in New Tab".into()
            };
            menu.child(
                popup::row("open-bookmark-pages", "external", label, palette).on_click(
                    cx.listener(move |view, _, window, cx| {
                        for url in &pages {
                            view.open_url(url.clone(), true, window, cx);
                        }
                    }),
                ),
            )
        })
        .when_some(copy_url, |menu, url| {
            menu.child(
                popup::row("copy-bookmark-url", "link", "Copy Address", palette).on_click(
                    cx.listener(move |view, _, window, cx| {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(url.clone()));
                        view.close_popup(window, cx);
                    }),
                ),
            )
        })
        .child(popup::separator(palette))
        .child(
            popup::row("rename-bookmark", "compose", "Rename…", palette).on_click(cx.listener(
                move |view, _, window, cx| {
                    view.begin_input(Popup::RenameBookmark(index, child), &title, window, cx)
                },
            )),
        )
        .when(can_move, |body| {
            body.child(
                popup::row("move-bookmark", "folder", "Move to Folder…", palette).on_click(
                    cx.listener(move |view, _, window, cx| {
                        view.toggle_popup(Popup::MoveBookmark(index, child), window, cx)
                    }),
                ),
            )
        })
        .child(
            popup::row("remove-bookmark", "trash", "Remove", palette).on_click(cx.listener(
                move |view, _, _, cx| {
                    view.remove_bookmark(index, child);
                    view.dismiss_popup();
                    view.save_profile();
                    cx.notify();
                },
            )),
        )
}

pub(crate) fn destinations(
    browser: &BrowserWindow,
    source: usize,
    child: Option<usize>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    popup::body("Move Bookmark", palette)
        .when(child.is_some(), |body| {
            body.child(
                popup::row("move-to-bookmark-bar", "bookmark", "Bookmarks Bar", palette).on_click(
                    cx.listener(move |view, _, _, cx| view.move_bookmark(source, child, None, cx)),
                ),
            )
        })
        .children(
            browser
                .profile
                .bookmarks
                .iter()
                .enumerate()
                .filter_map(|(index, folder)| {
                    let Bookmark::Folder { title, .. } = folder else {
                        return None;
                    };
                    (index != source).then(|| {
                        popup::row(("move-to-folder", index), "folder", title.clone(), palette)
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.move_bookmark(source, child, Some(index), cx)
                            }))
                    })
                }),
        )
}

fn bookmark_title(browser: &BrowserWindow, index: usize, child: Option<usize>) -> String {
    match browser.profile.bookmarks.get(index) {
        Some(Bookmark::Page(page)) => page.title.clone(),
        Some(Bookmark::Folder { title, pages }) => child
            .and_then(|i| pages.get(i).map(|page| &page.title))
            .unwrap_or(title)
            .clone(),
        None => "Bookmark".into(),
    }
}
