use browser_core::{NEW_TAB, NavigationCommand};
use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::{icons::icon, lively::Palette, toolbar::round_button, window::BrowserWindow};

use super::{
    Popup,
    rows::{actionable, chevron, hint, menu_row},
};

pub(super) fn page_actions(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tab = browser.tabs.active();
    let on_page = tab.is_some_and(|tab| tab.address != NEW_TAB);
    let bookmarked = tab.is_some_and(|tab| browser.profile.is_bookmarked(&tab.address));
    let mac = cfg!(target_os = "macos");

    div()
        .child(zoom_row(browser, palette, cx))
        .when(!browser.kind.is_private(), |body| {
            body.child(
                menu_row(
                    "bookmark-page",
                    if bookmarked { "star-fill" } else { "star" },
                    if bookmarked {
                        "Remove Bookmark"
                    } else {
                        "Bookmark This Page"
                    },
                    palette,
                )
                .child(hint(if mac { "⌘D" } else { "Ctrl+D" }, palette))
                .when(!on_page, |row| row.opacity(0.48))
                .when(on_page, |row| {
                    actionable(row, palette).on_click(super::listen(cx, |view, _, window, cx| {
                        view.toggle_bookmark(cx);
                        view.close_popup(window, cx);
                    }))
                }),
            )
        })
        .when_some(tab, |body, tab| {
            let id = tab.id;
            let paired = browser.tabs.split_partner(id).is_some();
            body.child(
                actionable(
                    menu_row(
                        "pin-tab",
                        "pin",
                        if tab.pinned { "Unpin Tab" } else { "Pin Tab" },
                        palette,
                    ),
                    palette,
                )
                .on_click(super::listen(cx, move |view, _, window, cx| {
                    view.tabs.toggle_pin(id);
                    view.close_popup(window, cx);
                })),
            )
            .child(
                menu_row(
                    "split-view",
                    "split",
                    if paired {
                        "Close Split View"
                    } else {
                        "Open in Split View"
                    },
                    palette,
                )
                .when(tab.pinned, |row| row.opacity(0.48))
                .when(!tab.pinned, |row| {
                    actionable(row, palette).on_click(super::listen(
                        cx,
                        move |view, _, window, cx| {
                            if paired {
                                view.separate_split(id, window, cx);
                            } else {
                                view.toggle_popup(Popup::SplitPicker(id), window, cx);
                            }
                        },
                    ))
                }),
            )
        })
        .child(
            menu_row("find-page", "document-search", "Find in Page…", palette)
                .when(!on_page, |row| row.opacity(0.48))
                .when(on_page, |row| {
                    actionable(row, palette).on_click(super::listen(cx, |view, _, window, cx| {
                        view.show_find(window, cx)
                    }))
                }),
        )
        .children(translation_rows(browser, palette, cx))
        .child(
            menu_row("print", "printer", "Print…", palette)
                .when(!on_page, |row| row.opacity(0.48))
                .when(on_page, |row| {
                    actionable(row, palette).on_click(super::listen(cx, |view, _, window, cx| {
                        view.close_popup(window, cx);
                        view.command(NavigationCommand::Print);
                    }))
                }),
        )
        .child(
            menu_row("copy-link", "link", "Copy Link", palette)
                .child(hint(if mac { "⇧⌘C" } else { "Ctrl+Shift+C" }, palette))
                .when(!on_page, |row| row.opacity(0.48))
                .when(on_page, |row| {
                    actionable(row, palette).on_click(super::listen(cx, |view, _, window, cx| {
                        view.copy_address(cx);
                        view.close_popup(window, cx);
                    }))
                }),
        )
}

fn translation_rows(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> [gpui::Stateful<Div>; 2] {
    let enabled = browser.can_translate();
    let translating = browser.is_translating();
    let (code, language) = browser.translation_target();
    [
        menu_row(
            "translate",
            "translate",
            if translating {
                "Show Original".to_string()
            } else {
                format!("Translate to {language}")
            },
            palette,
        )
        .when(!enabled, |row| row.opacity(0.48))
        .when(enabled, |row| {
            actionable(row, palette).on_click(super::listen(cx, move |view, _, window, cx| {
                if translating {
                    view.restore_original_page(window, cx);
                } else {
                    view.translate_page(code, window, cx);
                }
            }))
        }),
        menu_row(
            "translate-other",
            "globe",
            "Translate to Another Language…",
            palette,
        )
        .child(chevron(palette))
        .when(!enabled, |row| row.opacity(0.48))
        .when(enabled, |row| {
            actionable(row, palette).on_click(super::listen(cx, |view, _, window, cx| {
                view.toggle_popup(Popup::TranslateLanguages, window, cx);
            }))
        }),
    ]
}

fn zoom_row(browser: &BrowserWindow, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
    let zoom = browser.page_zoom();
    let control = |id, glyph, enabled| {
        round_button(id, 26., palette, enabled)
            .border_1()
            .border_color(rgb(palette.line))
            .child(icon(glyph, 13., palette.ink))
    };
    div()
        .h(px(38.))
        .px(px(9.))
        .gap(px(8.))
        .flex()
        .items_center()
        .text_size(px(13.))
        .child(icon("zoom", 16., palette.muted))
        .child(div().flex_1().min_w_0().truncate().child("Zoom"))
        .child(
            control("zoom-out", "minus", zoom.is_some_and(|zoom| zoom > 25)).on_click(
                super::listen(cx, |view, _, _, cx| view.change_zoom(Some(false), cx)),
            ),
        )
        .child(
            div()
                .id("zoom-reset")
                .w(px(42.))
                .flex_none()
                .text_center()
                .rounded(px(5.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("{}%", zoom.unwrap_or(100)))
                .when(zoom.is_some(), |label| {
                    actionable(label, palette).on_click(super::listen(cx, |view, _, _, cx| {
                        view.change_zoom(None, cx)
                    }))
                }),
        )
        .child(
            control("zoom-in", "plus", zoom.is_some_and(|zoom| zoom < 500)).on_click(
                super::listen(cx, |view, _, _, cx| view.change_zoom(Some(true), cx)),
            ),
        )
        .child(div().w(px(1.)).h(px(20.)).flex_none().bg(rgb(palette.line)))
        .child(
            control("fullscreen", "expand", true).on_click(super::listen(
                cx,
                |view, _, window, cx| {
                    view.close_popup(window, cx);
                    window.toggle_fullscreen();
                },
            )),
        )
}
