//! The rows of the browser menu that are about the page in front: how big it is, how the tabs are
//! laid out, and what can be done with it.

use browser_core::{NEW_TAB, NavigationCommand};
use design_tokens::Tokens;
use gpui::{
    App, BoxShadow, ClickEvent, Context, Div, FontWeight, Stateful, Window, div, point, prelude::*,
    px, rgba,
};

use crate::{
    chrome::popup::look,
    icons::icon,
    lively::{self, Palette},
    window::BrowserWindow,
};

use super::{
    Popup,
    rows::{actionable, chevron, hint, keys, menu_row, unavailable},
};

/// A row that holds controls: its icon and its name, `height` high, and the controls after them.
fn control_row(height: f32, glyph: &'static str, name: &'static str, palette: Palette) -> Div {
    div()
        .h(px(height))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(2.))
        .pl(px(10.))
        .pr(px(4.))
        .text_size(px(14.))
        .line_height(px(20.))
        .child(look::glyph(glyph, 15., palette))
        .child(div().flex_1().min_w_0().truncate().pl(px(10.)).child(name))
}

/// A button of the zoom row: 32 wide and 30 high, on a hairline ring of its own.
fn square_button(
    id: &'static str,
    glyph: &'static str,
    enabled: bool,
    palette: Palette,
) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    let button = div()
        .id(id)
        .flex_none()
        .w(px(32.))
        .h(px(30.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .border_1()
        .border_color(tokens.hairline_control)
        .child(icon(
            glyph,
            13.,
            if enabled {
                palette.ink
            } else {
                palette.disabled
            },
        ));
    if enabled {
        actionable(button, palette)
    } else {
        button
    }
}

/// How big the page is drawn, with the button that makes the window fill the screen after it.
pub(super) fn zoom_row(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let zoom = browser.page_zoom();
    let tokens = Tokens::of(palette.dark);
    control_row(40., "menu-zoom", "Zoom", palette)
        .child(
            square_button(
                "zoom-out",
                "menu-minus",
                zoom.is_some_and(|zoom| zoom > 25),
                palette,
            )
            .on_click(super::listen(cx, |view, _, _, cx| {
                view.change_zoom(Some(false), cx)
            })),
        )
        .child(
            div()
                .id("zoom-reset")
                .flex_none()
                .w(px(50.))
                .h(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("{}%", zoom.unwrap_or(100)))
                .when(zoom.is_some(), |label| {
                    actionable(label, palette).on_click(super::listen(cx, |view, _, _, cx| {
                        view.change_zoom(None, cx)
                    }))
                }),
        )
        .child(
            square_button(
                "zoom-in",
                "menu-plus",
                zoom.is_some_and(|zoom| zoom < 500),
                palette,
            )
            .on_click(super::listen(cx, |view, _, _, cx| {
                view.change_zoom(Some(true), cx)
            })),
        )
        .child(
            div()
                .flex_none()
                .w(px(1.))
                .h(px(20.))
                .mx(px(4.))
                .bg(tokens.hairline_card),
        )
        .child(
            square_button("fullscreen", "menu-fullscreen", true, palette).on_click(super::listen(
                cx,
                |view, _, window, cx| {
                    view.close_popup(window, cx);
                    window.toggle_fullscreen();
                },
            )),
        )
}

/// One of the choices of a row of chips: its icon and its name, on the white of a chosen chip.
fn chip(
    id: &'static str,
    glyph: &'static str,
    name: &'static str,
    chosen: bool,
    palette: Palette,
) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    let chip = div()
        .id(id)
        .flex_none()
        .h(px(30.))
        .flex()
        .items_center()
        .gap(px(6.))
        .pl(px(8.))
        .pr(px(10.))
        .rounded(px(8.))
        .text_size(px(13.))
        .line_height(px(20.))
        .font_weight(if chosen {
            FontWeight::SEMIBOLD
        } else {
            lively::MEDIUM
        })
        .child(icon(glyph, 14., palette.ink))
        .child(name);
    if chosen {
        chip.bg(tokens.card).shadow(vec![BoxShadow {
            color: rgba(if palette.dark { 0x00000057 } else { 0x0000001A }).into(),
            offset: point(px(0.), px(1.)),
            blur_radius: px(2.),
            spread_radius: px(0.),
        }])
    } else {
        chip.cursor_pointer()
            .hover(move |style| style.bg(tokens.hover_ghost))
    }
}

/// How the tabs are laid out: down the side, or across the top.
pub(super) fn layout_row(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tokens = Tokens::of(palette.dark);
    control_row(44., "menu-layout", "Tabs", palette).child(
        div()
            .flex_none()
            .flex()
            .gap(px(2.))
            .p(px(2.))
            .rounded(px(10.))
            .bg(tokens.fill_track)
            .children(
                [
                    ("vertical-tabs", "menu-vertical", "Vertical", false),
                    ("horizontal-tabs", "menu-horizontal", "Horizontal", true),
                ]
                .map(|(id, glyph, name, horizontal)| {
                    let chosen = browser.profile.horizontal_tabs == horizontal;
                    let chip = chip(id, glyph, name, chosen, palette);
                    chip.on_click(super::listen(cx, move |view, _, window, cx| {
                        view.profile.horizontal_tabs = horizontal;
                        view.profile.hide_tabs = false;
                        view.save_profile();
                        view.close_popup(window, cx);
                    }))
                }),
            ),
    )
}

/// How the browser is lit, as the canvas has it: a choice of light or dark in place. A private
/// window is always dark, and has no choice to make.
pub(super) fn theme_row(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Option<Div> {
    if browser.kind.is_private() {
        return None;
    }
    let tokens = Tokens::of(palette.dark);
    let light = browser.is_light();
    Some(
        control_row(44., "menu-moon", "Theme", palette).child(
            div()
                .flex_none()
                .flex()
                .gap(px(2.))
                .p(px(2.))
                .rounded(px(10.))
                .bg(tokens.fill_track)
                .children(
                    [
                        ("theme-light", "menu-sun", "Light", true),
                        ("theme-dark", "menu-moon", "Dark", false),
                    ]
                    .map(|(id, glyph, name, is_light)| {
                        let chip = chip(id, glyph, name, light == is_light, palette);
                        chip.on_click(super::listen(cx, move |view, _, window, cx| {
                            view.change_setting(
                                "theme",
                                if is_light { "light" } else { "dark" },
                                window,
                                cx,
                            );
                        }))
                    }),
                ),
        ),
    )
}

/// What can be done with the tab in front: bookmark it, pin it, put it beside another, open the
/// menu of its tab, copy its address.
pub(super) fn tab_rows(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tab = browser.tabs.active();
    let on_page = tab.is_some_and(|tab| tab.address != NEW_TAB);
    let bookmarked = tab.is_some_and(|tab| browser.profile.is_bookmarked(&tab.address));
    div()
        .when(!browser.kind.is_private(), |rows| {
            rows.child(usable_when(
                menu_row(
                    "bookmark-page",
                    if bookmarked {
                        "menu-star-filled"
                    } else {
                        "menu-star"
                    },
                    if bookmarked {
                        "Remove bookmark"
                    } else {
                        "Bookmark this page"
                    },
                    palette,
                )
                .child(hint(keys("⌘D", "Ctrl+D"), palette)),
                on_page,
                palette,
                super::listen(cx, |view, _, window, cx| {
                    view.toggle_bookmark(cx);
                    view.close_popup(window, cx);
                }),
            ))
        })
        .when_some(tab, |rows, tab| {
            let id = tab.id;
            let paired = browser.tabs.split_partner(id).is_some();
            rows.child(
                actionable(
                    menu_row(
                        "pin-tab",
                        if tab.pinned {
                            "menu-pin-filled"
                        } else {
                            "menu-pin"
                        },
                        if tab.pinned { "Unpin tab" } else { "Pin tab" },
                        palette,
                    ),
                    palette,
                )
                .on_click(super::listen(cx, move |view, _, window, cx| {
                    view.tabs.toggle_pin(id);
                    view.close_popup(window, cx);
                })),
            )
            .child(usable_when(
                menu_row(
                    "split-view",
                    "menu-split",
                    if paired {
                        "Close split view"
                    } else {
                        "Open in split view"
                    },
                    palette,
                ),
                !tab.pinned,
                palette,
                super::listen(cx, move |view, _, window, cx| {
                    if paired {
                        view.separate_split(id, window, cx);
                    } else {
                        view.toggle_popup(Popup::SplitPicker(id), window, cx);
                    }
                }),
            ))
            .child(
                actionable(menu_row("tab", "menu-tab", "Tab", palette), palette)
                    .child(chevron(palette))
                    .on_click(super::listen(cx, move |view, _, window, cx| {
                        // The menu the tab's right click opens, where the pointer is: on macOS a
                        // menu of the system's, which no window's edge cuts off.
                        view.show_context_at_pointer(Popup::Tab(id), window, cx)
                    })),
            )
        })
        .child(usable_when(
            menu_row("copy-link", "menu-link", "Copy link", palette)
                .child(hint(keys("⇧⌘C", "Ctrl+Shift+C"), palette)),
            on_page,
            palette,
            super::listen(cx, |view, _, window, cx| {
                view.copy_address(cx);
                view.close_popup(window, cx);
            }),
        ))
}

/// What the page offers that is of the page: find in it, translate it, print it.
pub(super) fn page_tools(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let on_page = browser
        .tabs
        .active()
        .is_some_and(|tab| tab.address != NEW_TAB);
    let enabled = browser.can_translate();
    let translating = browser.is_translating();
    let (code, language) = browser.translation_target();
    div()
        .child(usable_when(
            menu_row("print", "menu-print", "Print…", palette)
                .child(hint(keys("⌘P", "Ctrl+P"), palette)),
            on_page,
            palette,
            super::listen(cx, |view, _, window, cx| {
                view.close_popup(window, cx);
                view.command(NavigationCommand::Print);
            }),
        ))
        .child(usable_when(
            menu_row(
                "translate",
                "menu-translate",
                if translating {
                    "Show original".to_string()
                } else {
                    format!("Translate to {language}")
                },
                palette,
            ),
            enabled,
            palette,
            super::listen(cx, move |view, _, window, cx| {
                if translating {
                    view.restore_original_page(window, cx);
                } else {
                    view.translate_page(code, window, cx);
                }
            }),
        ))
        .child(usable_when(
            menu_row(
                "translate-other",
                "menu-globe",
                "Translate to another language…",
                palette,
            )
            .child(chevron(palette)),
            enabled,
            palette,
            super::listen(cx, |view, _, window, cx| {
                view.toggle_popup(Popup::TranslateLanguages, window, cx);
            }),
        ))
        .child(usable_when(
            menu_row("find-page", "menu-find", "Find in page…", palette)
                .child(hint(keys("⌘F", "Ctrl+F"), palette)),
            on_page,
            palette,
            super::listen(cx, |view, _, window, cx| view.show_find(window, cx)),
        ))
}

/// The row as it is where it can be used, with what it does when pressed, and where it cannot,
/// fainter and with nothing to press.
fn usable_when<H>(row: Stateful<Div>, usable: bool, palette: Palette, handler: H) -> Stateful<Div>
where
    H: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
{
    if usable {
        actionable(row, palette).on_click(handler)
    } else {
        unavailable(row)
    }
}
