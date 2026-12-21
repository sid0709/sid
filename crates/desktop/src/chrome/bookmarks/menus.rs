use crate::{
    chrome::popup::{self, Popup},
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
                link_row(browser, page, Some((index, None)), palette, cx, index).into_any_element()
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
        .when(!browser.kind.is_private(), |menu| {
            menu.child(
                popup::row("new-folder", "plus", "New Folder…", palette).on_click(cx.listener(
                    |view, _, window, cx| view.begin_input(Popup::AddFolder(None), "", window, cx),
                )),
            )
        })
}

pub(crate) fn folder(
    browser: &BrowserWindow,
    index: usize,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let Some(Bookmark::Folder {
        title,
        pages,
        folders,
    }) = browser.profile.bookmarks.get(index)
    else {
        return popup::body("Bookmarks", palette);
    };
    // The folders inside, each with its pages, after this folder's own pages; those pages
    // open from here and are edited in the bookmark manager.
    let inside: Vec<_> = browser_core::bookmark_tree::folder_paths(folders)
        .into_iter()
        .filter_map(|(path, name)| {
            let folder = browser_core::bookmark_tree::folder(folders, &path)?;
            let Bookmark::Folder { pages, .. } = folder else {
                return None;
            };
            Some((name, pages.clone()))
        })
        .collect();
    let mut row_index = pages.len();
    let nested = inside.into_iter().flat_map(|(name, pages)| {
        let heading = popup::detail(name, palette).into_any_element();
        let rows: Vec<_> = pages
            .iter()
            .map(|page| {
                row_index += 1;
                link_row(browser, page, None, palette, cx, row_index).into_any_element()
            })
            .collect();
        std::iter::once(heading).chain(rows)
    });
    popup::body(title.clone(), palette)
        .child(
            popup::scroll("folder-bookmarks")
                .children(
                    pages
                        .iter()
                        .enumerate()
                        .map(|(i, page)| {
                            link_row(browser, page, Some((index, Some(i))), palette, cx, i)
                        })
                        .map(IntoElement::into_any_element),
                )
                .children(nested.collect::<Vec<_>>()),
        )
        .when(!browser.kind.is_private(), |menu| {
            menu.child(
                popup::row(
                    "add-folder-bookmark",
                    "plus",
                    "Bookmark Current Page Here",
                    palette,
                )
                .on_click(cx.listener(move |view, _, _, cx| view.bookmark_into_folder(index, cx))),
            )
        })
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
                    .map(|(i, page)| link_row(browser, page, None, palette, cx, i)),
            ),
        )
}

fn link_row(
    browser: &BrowserWindow,
    page: &Link,
    bookmark: Option<(usize, Option<usize>)>,
    palette: Palette,
    cx: &Context<BrowserWindow>,
    index: usize,
) -> impl IntoElement {
    let url = page.url.clone();
    popup::icon_row(
        ("saved-link", index),
        browser.bookmark_icon(&page.url, 15., palette.muted, palette.dark),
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
