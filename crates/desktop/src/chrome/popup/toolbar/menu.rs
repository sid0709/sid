use browser_core::NEW_TAB;
use gpui::{Context, Div, Stateful, div, prelude::*, px, rgb};

use crate::{icons::icon, lively::Palette, window::BrowserWindow};

use super::{
    Popup,
    page::page_actions,
    rows::{actionable, chevron, footer_button, menu_row, popup_row, section, tile},
};

pub(in crate::chrome::popup) fn browser_menu(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(12.))
        .child(
            div()
                .flex()
                .gap(px(8.))
                .child(
                    actionable(tile("new-tab", "plus-square", "New Tab", palette), palette)
                        .on_click(super::listen(cx, |view, _, window, cx| {
                            view.request_new_tab(window, cx)
                        })),
                )
                .child(
                    actionable(
                        tile("new-window", "window-plus", "New Window", palette),
                        palette,
                    )
                    .on_click(super::listen(cx, |view, _, window, cx| {
                        view.open_new_window(view.kind.regular(), window, cx)
                    })),
                )
                .child(
                    actionable(tile("incognito", "eye-off", "Incognito", palette), palette)
                        .on_click(super::listen(cx, |view, _, window, cx| {
                            view.open_new_window(view.kind.incognito(), window, cx)
                        })),
                ),
        )
        .child(section(
            "This page",
            palette,
            page_actions(browser, palette, cx),
        ))
        .child(section(
            "Browser",
            palette,
            browser_actions(browser, palette, cx),
        ))
        .child(
            div().flex().justify_between().children(
                [
                    ("about-sid", "info", "About Sid", "sid://settings/help"),
                    ("settings", "gear", "Settings", "sid://settings"),
                ]
                .map(|(id, glyph, label, address)| {
                    actionable(footer_button(id, glyph, label, palette), palette).on_click(
                        super::listen(cx, move |view, _, window, cx| {
                            view.open_builtin(address, window, cx)
                        }),
                    )
                }),
            ),
        )
}

fn browser_actions(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    div()
        .child(
            actionable(
                menu_row("start-page", "home", "Start Page", palette),
                palette,
            )
            .on_click(super::listen(cx, |view, _, window, cx| {
                view.open_url(NEW_TAB.into(), false, window, cx)
            })),
        )
        .children(
            [
                (
                    "bookmarks",
                    "bookmarks-stack",
                    "Bookmarks",
                    "sid://settings/bookmarks",
                ),
                (
                    "collections",
                    "bookmarks-stack",
                    "Collections",
                    "sid://settings/collections",
                ),
                ("history", "history", "History", "sid://settings/history"),
                (
                    "downloads",
                    "download-circle",
                    "Downloads",
                    "sid://settings/downloads/history",
                ),
            ]
            .map(|(id, glyph, label, address)| builtin_row(id, glyph, label, address, palette, cx)),
        )
        .child(popup_row(
            "reading-list",
            "reading-list",
            "Reading List",
            Popup::ReadingList,
            palette,
            cx,
        ))
        .when_some(browser.tabs.active(), |group, tab| {
            let id = tab.id;
            group.child(
                actionable(menu_row("tab", "copy", "Tab", palette), palette)
                    .child(chevron(palette))
                    .on_click(super::listen(cx, move |view, _, window, cx| {
                        // The menu the tab's right click opens, where the pointer is: on macOS a
                        // menu of the system's, which no window's edge cuts off.
                        view.show_context_at_pointer(Popup::Tab(id), window, cx)
                    })),
            )
        })
        .child(popup_row(
            "extensions",
            "extension",
            "Extensions",
            Popup::Extensions,
            palette,
            cx,
        ))
        .child(tabs_layout(browser, palette, cx))
}

fn builtin_row(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    address: &'static str,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    actionable(menu_row(id, glyph, label, palette), palette)
        .on_click(super::listen(cx, move |view, _, window, cx| {
            view.open_builtin(address, window, cx)
        }))
}

fn tabs_layout(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    menu_row("tabs-layout", "columns", "Tabs", palette)
        .h(px(34.))
        .child(
            div()
                .flex()
                .gap(px(2.))
                .p(px(2.))
                .rounded_full()
                .bg(rgb(palette.wash))
                .children(
                    [
                        ("vertical-tabs", "rail", false),
                        ("horizontal-tabs", "top-tabs", true),
                    ]
                    .map(|(id, glyph, horizontal)| {
                        let selected = browser.profile.horizontal_tabs == horizontal;
                        div()
                            .id(id)
                            .w(px(32.))
                            .h(px(24.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_full()
                            .cursor_pointer()
                            .hover(move |style| style.bg(rgb(palette.outline)))
                            .when(selected, |button| {
                                button.bg(rgb(palette.outline)).shadow(palette.tab_lift())
                            })
                            .child(icon(
                                glyph,
                                16.,
                                if selected { palette.ink } else { palette.muted },
                            ))
                            .on_click(super::listen(cx, move |view, _, window, cx| {
                                view.profile.horizontal_tabs = horizontal;
                                view.profile.hide_tabs = false;
                                view.save_profile();
                                view.close_popup(window, cx);
                            }))
                    }),
                ),
        )
}
