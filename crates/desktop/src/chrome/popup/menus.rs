use browser_core::{BookmarkBar, NEW_TAB, NavigationCommand, TabId};
use gpui::{Context, Div, div, prelude::*, px};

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
    super::menu_body(palette)
        .child(
            row("new-tab-right", "plus", "New Tab to the Right", palette).on_click(
                cx.listener(move |view, _, window, cx| view.new_tab_after(id, window, cx)),
            ),
        )
        .when(!tab.pinned, |menu| {
            menu.child(
                row("group-tab", "folder", "Add Tab to Group…", palette).on_click(cx.listener(
                    move |view, _, window, cx| {
                        view.begin_input(Popup::GroupTab(id), "", window, cx)
                    },
                )),
            )
            .child(
                row("move-tab-workspace", "move", "Move to Workspace…", palette).on_click(
                    cx.listener(move |view, _, window, cx| {
                        view.toggle_popup(Popup::MoveTab(id), window, cx)
                    }),
                ),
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
        .child(super::separator(palette))
        .child(
            row("reload-tab", "reload", "Reload", palette).on_click(cx.listener(
                move |view, _, window, cx| {
                    view.activate(id, window, cx);
                    view.command(NavigationCommand::Reload);
                },
            )),
        )
        .child(row("duplicate-tab", "copy", "Duplicate", palette).on_click(
            cx.listener(move |view, _, window, cx| {
                view.open_url(address.clone(), true, window, cx)
            }),
        ))
        .child(
            row(
                "pin-tab",
                "pin",
                if tab.pinned { "Unpin" } else { "Pin" },
                palette,
            )
            .on_click(cx.listener(move |view, _, window, cx| {
                view.tabs.toggle_pin(id);
                view.close_popup(window, cx);
            })),
        )
        .child(super::separator(palette))
        .child(super::context::tab_layout(browser, palette, cx))
        .child(super::separator(palette))
        .child(
            row("menu-close-tab", "close", "Close", palette)
                .on_click(cx.listener(move |view, _, window, cx| view.close(id, window, cx))),
        )
        .child(
            row("close-other-tabs", "close", "Close Other Tabs", palette).on_click(
                cx.listener(move |view, _, window, cx| close_related(view, id, false, window, cx)),
            ),
        )
        .child(
            row(
                "close-tabs-right",
                "close",
                "Close Tabs to the Right",
                palette,
            )
            .on_click(
                cx.listener(move |view, _, window, cx| close_related(view, id, true, window, cx)),
            ),
        )
        .child(super::context::reopen(browser, palette, cx))
}

fn close_related(
    browser: &mut BrowserWindow,
    id: TabId,
    to_right: bool,
    window: &mut gpui::Window,
    cx: &mut Context<BrowserWindow>,
) {
    browser.activate(id, window, cx);
    let tabs: Vec<_> = browser
        .tabs
        .visible()
        .map(|tab| (tab.id, tab.pinned))
        .collect();
    let first = if to_right {
        tabs.iter()
            .position(|(tab, _)| *tab == id)
            .map_or(tabs.len(), |index| index + 1)
    } else {
        0
    };
    for (tab, pinned) in tabs.into_iter().skip(first) {
        if tab != id && !pinned {
            browser.close(tab, window, cx);
        }
    }
}

pub(super) fn move_tab(
    browser: &BrowserWindow,
    tab: TabId,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    body("Move to Workspace", palette).child(
        scroll("workspace-destinations").children(
            browser
                .workspace_names()
                .enumerate()
                .filter(|(index, _)| *index != browser.tabs.workspace())
                .map(|(index, name)| {
                    row(
                        ("tab-workspace", index),
                        workspace_style(index).0,
                        name.to_owned(),
                        palette,
                    )
                    .on_click(cx.listener(move |view, _, window, cx| {
                        if view.tabs.move_to_workspace(tab, index) {
                            view.selection_changed(window, cx);
                        }
                        view.close_popup(window, cx);
                    }))
                }),
        ),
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
                    let (glyph, _) = workspace_style(index);
                    row(("workspace", index), glyph, label.to_owned(), palette)
                        .child(div().flex_1())
                        .when(index == browser.tabs.workspace(), |row| {
                            row.child(icon("check", 14., accent(palette)))
                        })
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
