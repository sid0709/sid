use browser_core::{EditCommand, NEW_TAB, NavigationCommand};
use gpui::{ClipboardItem, Context, Div, div, prelude::*, px};

use crate::{lively::Palette, window::BrowserWindow};

use super::{Popup, menu_body, row, separator};

pub(super) fn address(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    menu_body(palette)
        .child(
            row("context-address-copy", "link", "Copy Link", palette)
                .when(browser.shows_start_page(), |item| item.opacity(0.34))
                .when(!browser.shows_start_page(), |item| {
                    item.on_click(cx.listener(|view, _, window, cx| {
                        view.copy_address(cx);
                        view.close_popup(window, cx);
                    }))
                }),
        )
        .child(
            row("context-address-edit", "compose", "Edit Address", palette)
                .on_click(cx.listener(|view, _, window, cx| view.focus_address(window, cx))),
        )
        .child(separator(palette))
        .child(
            row(
                "context-address-full",
                "globe",
                "Always Show Full URLs",
                palette,
            )
            .on_click(cx.listener(|view, _, window, cx| view.toggle_full_urls(window, cx))),
        )
}

pub(super) fn start_page(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    menu_body(palette)
        .child(
            row("start-new-tab", "plus", "New Tab", palette)
                .on_click(cx.listener(|view, _, window, cx| view.new_tab(window, cx))),
        )
        .child(
            row(
                "start-customize-page",
                "controls",
                "Customize Start Page",
                palette,
            )
            .on_click(cx.listener(|view, _, window, cx| {
                view.close_popup(window, cx);
                view.start_customize = true;
                cx.notify();
            })),
        )
        .child(
            row("start-show-bookmarks", "bookmark", "Bookmarks", palette).on_click(
                cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Bookmarks, window, cx)),
            ),
        )
}
pub(super) fn page(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let nav = browser
        .tabs
        .active()
        .map(|tab| tab.navigation)
        .unwrap_or_default();
    let mut menu = menu_body(palette);
    if let Some(link) = &browser.page_menu.link {
        let (open, copy) = (link.clone(), link.clone());
        menu = menu
            .child(
                row("open-link", "external", "Open Link in New Tab", palette).on_click(
                    cx.listener(move |view, _, window, cx| {
                        view.open_url(open.clone(), true, window, cx)
                    }),
                ),
            )
            .child(
                row("copy-link", "link", "Copy Link Address", palette).on_click(cx.listener(
                    move |view, _, window, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()));
                        view.close_popup(window, cx);
                    },
                )),
            )
            .child(separator(palette));
    }
    if browser.page_menu.editable || browser.page_menu.has_selection {
        let mut edits = vec![("copy", "Copy", EditCommand::Copy)];
        if browser.page_menu.editable {
            edits.insert(0, ("compose", "Cut", EditCommand::Cut));
            edits.push(("document", "Paste", EditCommand::Paste));
            edits.push(("steps", "Select All", EditCommand::SelectAll));
        }
        menu = menu
            .children(edits.into_iter().map(|(glyph, label, command)| {
                page_command(
                    glyph,
                    label,
                    true,
                    NavigationCommand::Edit(command),
                    palette,
                    cx,
                )
            }))
            .child(separator(palette));
    }
    menu.child(page_command(
        "back",
        "Back",
        nav.can_go_back,
        NavigationCommand::Back,
        palette,
        cx,
    ))
    .child(page_command(
        "forward",
        "Forward",
        nav.can_go_forward,
        NavigationCommand::Forward,
        palette,
        cx,
    ))
    .child(page_command(
        "reload",
        "Reload",
        !browser.shows_start_page(),
        NavigationCommand::Reload,
        palette,
        cx,
    ))
    .child(separator(palette))
    .child(
        row(
            "ask-about-page",
            "sid-mark",
            "Ask the Agent About This Page",
            palette,
        )
        .on_click(cx.listener(|view, _, window, cx| {
            view.close_popup(window, cx);
            if !view.sidebar.open {
                view.toggle_agent(window, cx);
            }
        })),
    )
    .when(!browser.shows_start_page(), |menu| {
        menu.child(page_command(
            "document",
            "Print…",
            true,
            NavigationCommand::Print,
            palette,
            cx,
        ))
        .child(
            row("bookmark-context-page", "star", "Toggle Bookmark", palette).on_click(cx.listener(
                |view, _, window, cx| {
                    view.toggle_bookmark(cx);
                    view.close_popup(window, cx);
                },
            )),
        )
    })
}

fn page_command(
    glyph: &'static str,
    label: &'static str,
    enabled: bool,
    command: NavigationCommand,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    row(label, glyph, label, palette)
        .when(!enabled, |item| item.opacity(0.34))
        .when(enabled, |item| {
            item.on_click(cx.listener(move |view, _, window, cx| {
                view.close_popup(window, cx);
                view.command(command.clone());
            }))
        })
}

pub(super) fn tab_bar(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    menu_body(palette)
        .child(
            row("context-new-tab", "plus", "New Tab", palette)
                .on_click(cx.listener(|view, _, window, cx| view.new_tab(window, cx))),
        )
        .child(reopen(browser, palette, cx))
        .child(
            row("context-search-tabs", "search", "Search Tabs…", palette).on_click(cx.listener(
                |view, _, window, cx| view.begin_input(Popup::TabSearch, "", window, cx),
            )),
        )
        .child(separator(palette))
        .child(
            row(
                "context-bookmark-all",
                "bookmark",
                "Bookmark All Tabs",
                palette,
            )
            .on_click(cx.listener(|view, _, window, cx| {
                view.bookmark_all(cx);
                view.close_popup(window, cx);
            })),
        )
        .child(bookmark_visibility(browser, palette, cx))
        .child(tab_layout(browser, palette, cx))
}

pub(super) fn bookmark_bar(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    menu_body(palette)
        .child(
            row("context-add-bookmark", "plus", "Add Page…", palette).on_click(cx.listener(
                |view, _, window, cx| view.begin_input(Popup::AddBookmark, "", window, cx),
            )),
        )
        .child(
            row("context-add-folder", "folder", "Add Folder…", palette).on_click(cx.listener(
                |view, _, window, cx| view.begin_input(Popup::AddFolder, "", window, cx),
            )),
        )
        .child(separator(palette))
        .child(
            row(
                "context-bookmarks-manager",
                "bookmark",
                "Open Bookmarks Manager",
                palette,
            )
            .on_click(
                cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Bookmarks, window, cx)),
            ),
        )
        .child(bookmark_visibility(browser, palette, cx))
}

pub(super) fn reopen(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let can_reopen = browser.tabs.can_reopen();
    row("context-reopen", "history", "Reopen Closed Tab", palette)
        .when(!can_reopen, |item| item.opacity(0.34))
        .when(can_reopen, |item| {
            item.on_click(cx.listener(|view, _, window, cx| view.reopen_tab(window, cx)))
        })
}

pub(super) fn tab_layout(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let label = if browser.profile.horizontal_tabs {
        "Show Tabs Vertically"
    } else {
        "Show Tabs Horizontally"
    };
    row("context-tab-layout", "rail", label, palette).on_click(cx.listener(
        |view, _, window, cx| {
            view.profile.horizontal_tabs = !view.profile.horizontal_tabs;
            view.profile.hide_tabs = false;
            view.save_profile();
            view.close_popup(window, cx);
        },
    ))
}

fn bookmark_visibility(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let hidden = browser.profile.bookmark_bar == browser_core::BookmarkBar::Hidden;
    row(
        "context-bookmark-toggle",
        "bookmark",
        if hidden {
            "Show Bookmarks Bar"
        } else {
            "Hide Bookmarks Bar"
        },
        palette,
    )
    .on_click(cx.listener(move |view, _, window, cx| {
        view.profile.bookmark_bar = if hidden {
            browser_core::BookmarkBar::Always
        } else {
            browser_core::BookmarkBar::Hidden
        };
        view.save_profile();
        view.close_popup(window, cx);
    }))
}

pub(super) fn tab_search(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let query = browser.popup_input.read(cx).text().to_lowercase();
    super::body("Search Tabs", palette)
        .child(
            div()
                .border_1()
                .border_color(gpui::rgb(palette.outline))
                .rounded(px(8.))
                .px(px(8.))
                .child(browser.popup_input.clone()),
        )
        .child(
            super::scroll("search-tab-results").children(browser.tabs.visible().filter_map(
                |tab| {
                    let title = tab.label();
                    if !title.to_lowercase().contains(&query)
                        && !tab.address.to_lowercase().contains(&query)
                    {
                        return None;
                    }
                    let id = tab.id;
                    Some(
                        row(
                            ("select-tab", id.value()),
                            if tab.address == NEW_TAB {
                                "home"
                            } else {
                                "globe"
                            },
                            title.to_owned(),
                            palette,
                        )
                        .on_click(
                            cx.listener(move |view, _, window, cx| view.activate(id, window, cx)),
                        ),
                    )
                },
            )),
        )
}
