use browser_core::{BookmarkBar, NEW_TAB, TabId};
use gpui::{Context, Div, div, prelude::*, px, rgb};

use crate::{
    chrome::{accent, workspace_style},
    icons::icon,
    lively::Palette,
    window::BrowserWindow,
};

use super::{Popup, body, detail, row, scroll};

pub(super) fn browser_menu(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let (horizontal, light, show_agent) = (
        browser.profile.horizontal_tabs,
        browser.profile.light,
        browser.sidebar.open,
    );
    let bookmark_mode = match browser.profile.bookmark_bar {
        BookmarkBar::Always => "Bookmarks Bar: Always",
        BookmarkBar::StartPage => "Bookmarks Bar: Start Page",
        BookmarkBar::Hidden => "Bookmarks Bar: Hidden",
    };
    body("Sid", palette).child(
        scroll("browser-menu-items")
            .max_h(px(276.))
            .child(
                row("menu-new-tab", "plus", "New Tab", palette)
                    .on_click(cx.listener(|view, _, window, cx| view.new_tab(window, cx))),
            )
            .child(
                row("menu-bookmarks", "bookmark", "Bookmarks", palette).on_click(cx.listener(
                    |view, _, window, cx| view.toggle_popup(Popup::Bookmarks, window, cx),
                )),
            )
            .child(row("menu-history", "history", "History", palette).on_click(
                cx.listener(|view, _, window, cx| view.toggle_popup(Popup::History, window, cx)),
            ))
            .child(
                row("menu-workspaces", "home", "Workspaces", palette).on_click(cx.listener(
                    |view, _, window, cx| view.toggle_popup(Popup::Workspaces, window, cx),
                )),
            )
            .child(
                row(
                    "menu-tab-layout",
                    "rail",
                    if horizontal {
                        "Vertical Tabs"
                    } else {
                        "Horizontal Tabs"
                    },
                    palette,
                )
                .on_click(cx.listener(|view, _, window, cx| {
                    view.profile.horizontal_tabs = !view.profile.horizontal_tabs;
                    view.profile.hide_tabs = false;
                    view.save_profile();
                    view.close_popup(window, cx);
                })),
            )
            .child(
                row("menu-bookmark-visibility", "star", bookmark_mode, palette).on_click(
                    cx.listener(|view, _, _, cx| {
                        view.profile.bookmark_bar = match view.profile.bookmark_bar {
                            BookmarkBar::Always => BookmarkBar::StartPage,
                            BookmarkBar::StartPage => BookmarkBar::Hidden,
                            BookmarkBar::Hidden => BookmarkBar::Always,
                        };
                        view.save_profile();
                        cx.notify();
                    }),
                ),
            )
            .child(
                row(
                    "menu-appearance",
                    "moon",
                    if light {
                        "Dark Appearance"
                    } else {
                        "Light Appearance"
                    },
                    palette,
                )
                .on_click(cx.listener(|view, _, _, cx| {
                    view.profile.light = !view.profile.light;
                    view.save_profile();
                    cx.notify();
                })),
            )
            .child(
                row(
                    "menu-agent",
                    "sid-mark",
                    if show_agent {
                        "Hide Sid Panel"
                    } else {
                        "Show Sid Panel"
                    },
                    palette,
                )
                .on_click(cx.listener(|view, _, window, cx| view.toggle_agent(window, cx))),
            ),
    )
}

pub(super) fn tab(
    browser: &BrowserWindow,
    id: TabId,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let Some(tab) = browser.tabs.iter().find(|tab| tab.id == id) else {
        return body("Tab", palette);
    };
    let address = tab.address.clone();
    body(tab.label().to_owned(), palette)
        .child(
            row(
                "pin-tab",
                "pin",
                if tab.pinned { "Unpin Tab" } else { "Pin Tab" },
                palette,
            )
            .on_click(cx.listener(move |view, _, window, cx| {
                view.tabs.toggle_pin(id);
                view.close_popup(window, cx);
            })),
        )
        .when(!tab.pinned, |menu| {
            menu.child(
                row("group-tab", "folder", "Group Tab…", palette).on_click(cx.listener(
                    move |view, _, window, cx| {
                        view.begin_input(Popup::GroupTab(id), "", window, cx)
                    },
                )),
            )
        })
        .when(tab.group.is_some(), |menu| {
            menu.child(
                row("ungroup-tab", "close", "Remove from Group", palette).on_click(cx.listener(
                    move |view, _, window, cx| {
                        view.tabs.set_group(id, None);
                        view.close_popup(window, cx);
                    },
                )),
            )
        })
        .child(
            row("duplicate-tab", "copy", "Duplicate Tab", palette).on_click(cx.listener(
                move |view, _, window, cx| view.open_url(address.clone(), true, window, cx),
            )),
        )
        .child(
            row("menu-close-tab", "close", "Close Tab", palette)
                .on_click(cx.listener(move |view, _, window, cx| view.close(id, window, cx))),
        )
}

pub(super) fn workspaces(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    body("Workspaces", palette)
        .child(
            scroll("workspace-list").children(browser.workspace_names().enumerate().map(
                |(index, label)| {
                    let (glyph, color) = workspace_style(index);
                    row(("workspace", index), glyph, label.to_owned(), palette)
                        .child(div().flex_1())
                        .when(index == browser.tabs.workspace(), |row| {
                            row.child(icon("check", 14., accent(palette)))
                        })
                        .hover(move |style| style.bg(rgb(palette.wash)).text_color(rgb(color)))
                        .on_click(cx.listener(move |view, _, window, cx| {
                            view.switch_workspace(index, window, cx)
                        }))
                },
            )),
        )
        .child(
            row("create-workspace", "plus", "New Workspace…", palette).on_click(cx.listener(
                |view, _, window, cx| view.begin_input(Popup::AddWorkspace, "", window, cx),
            )),
        )
}

pub(super) fn site(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let Some(tab) = browser.tabs.active() else {
        return body("Site Information", palette);
    };
    if tab.address == NEW_TAB {
        return body("Sid Start Page", palette).child(detail("Built into Sid", palette));
    }
    let https = tab.address.starts_with("https://");
    let host = url::Url::parse(&tab.address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned));
    body(host.unwrap_or_else(|| "Site Information".into()), palette)
        .child(detail(if https { "HTTPS" } else { "HTTP" }, palette))
        .child(
            row("site-copy-address", "link", "Copy Address", palette).on_click(cx.listener(
                |view, _, window, cx| {
                    view.copy_address(cx);
                    view.close_popup(window, cx);
                },
            )),
        )
}
