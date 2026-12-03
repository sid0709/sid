use browser_core::{NEW_TAB, NavigationCommand};
use gpui::{
    Context, Div, FontWeight, MouseButton, MouseDownEvent, Stateful, div, prelude::*, px, rgb, rgba,
};

use crate::{
    app,
    chrome::{accent, tabs::HORIZONTAL_HEIGHT},
    icons::icon,
    lively::Palette,
    profile_picker::PickerMode,
    toolbar::{self, round_button},
    window::BrowserWindow,
};

use super::Popup;

pub(crate) const CORNER_RADIUS: i32 = 22;
const PROFILE_COLORS: [u32; 6] = [0x4285f4, 0xea579e, 0x70adf0, 0x9b79ee, 0x45ad92, 0xe99846];

pub(crate) fn surface(palette: Palette) -> u32 {
    if palette.dark {
        0x27272b
    } else {
        palette.surface
    }
}

pub(crate) fn overlay(
    browser: &BrowserWindow,
    popup: Popup,
    page_right: f32,
    height: f32,
    horizontal: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> impl IntoElement {
    let profile = popup == Popup::Profile;
    let button_size = toolbar::MENU_BUTTON_SIZE;
    let stride = button_size + toolbar::MENU_BUTTON_GAP;
    let buttons_right = page_right - toolbar::trailing_inset(horizontal);
    let buttons_left = buttons_right - stride - button_size;
    let center_x = buttons_right - button_size / 2. - if profile { stride } else { 0. };
    let center_y = toolbar::HEIGHT / 2. + if horizontal { HORIZONTAL_HEIGHT } else { 0. };
    let buttons_bottom = center_y + button_size / 2.;
    let width = (page_right - 16.).clamp(1., if profile { 340. } else { 300. });
    let left = (center_x - width + if profile { 56. } else { 30. })
        .clamp(8., (page_right - width - 8.).max(8.));
    let tip = (center_x - left - 12.).clamp(0., (width - 24.).max(0.));
    let top = buttons_bottom + 8.;
    let menu_height = (height - top - 8.).max(20.);

    div()
        .id("toolbar-popup-overlay")
        .absolute()
        .top(px(top - 11.))
        .left(px(left))
        .w(px(width))
        .pt(px(11.))
        .on_mouse_down_out(
            cx.listener(move |view, event: &MouseDownEvent, window, cx| {
                let on_menu_buttons = event.position.x >= px(buttons_left)
                    && event.position.x <= px(buttons_right)
                    && event.position.y >= px(buttons_bottom - button_size)
                    && event.position.y <= px(buttons_bottom);
                if event.button == MouseButton::Left
                    && !on_menu_buttons
                    && view.popup == Some(popup)
                {
                    view.close_popup(window, cx);
                }
            }),
        )
        .child(
            div()
                .id("toolbar-popup-scroll")
                .relative()
                .max_h(px(menu_height))
                .overflow_y_scroll()
                .child(browser.viewport.capture_overlay(CORNER_RADIUS))
                .child(super::panel(browser, popup, palette, cx)),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left(px(tip))
                .size(px(24.))
                .child(icon("popover-tip", 24., surface(palette)).absolute())
                .child(icon("popover-tip-outline", 24., palette.outline).absolute()),
        )
}

pub(crate) fn profile_mark(size: f32, id: Option<u64>) -> Div {
    let color = id.map_or(0x9396a1, |id| {
        PROFILE_COLORS[(id % PROFILE_COLORS.len() as u64) as usize]
    });
    avatar_ring(size, color)
}

fn avatar_ring(size: f32, color: u32) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border(px((size / 18.).max(1.)))
        .border_color(rgb(color))
        .child(div().size(px(size * 0.61)).rounded_full().bg(rgb(color)))
}

pub(super) fn profile(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let current = browser.profile_id;
    let others = app::directory(cx)
        .profiles()
        .iter()
        .filter(|profile| Some(profile.id) != current);

    div()
        .flex()
        .flex_col()
        .p(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .px(px(8.))
                .child(profile_mark(56., current))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_size(px(19.))
                                .line_height(px(23.))
                                .font_weight(FontWeight::BOLD)
                                .child(browser.profile_name(cx)),
                        )
                        .child(
                            div()
                                .mt(px(2.))
                                .text_size(px(11.5))
                                .line_height(px(14.))
                                .text_color(rgb(palette.muted))
                                .child(match current {
                                    Some(0) => "The agent works in this profile",
                                    Some(_) => "This window’s profile",
                                    None => "This session is temporary",
                                }),
                        ),
                )
                .when_some(current, |header, id| {
                    header.child(
                        round_button("edit-profile", 30., palette, true)
                            .child(icon("pencil", 14., palette.muted))
                            .on_click(cx.listener(move |view, _, window, cx| {
                                view.show_profile_picker(PickerMode::Rename(id), window, cx);
                            })),
                    )
                }),
        )
        .when(others.clone().next().is_some(), |panel| {
            panel
                .child(profile_divider(palette))
                .child(
                    div()
                        .px(px(8.))
                        .pb(px(4.))
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(palette.muted))
                        .child("OTHER PROFILES"),
                )
                .children(others.map(|profile| {
                    let id = profile.id;
                    actionable(
                        div()
                            .id(("profile-switch", id))
                            .flex()
                            .items_center()
                            .px(px(8.))
                            .h(px(40.))
                            .gap(px(12.))
                            .rounded(px(10.))
                            .text_size(px(13.))
                            .child(profile_mark(36., Some(id)))
                            .child(div().truncate().child(profile.name.clone())),
                        palette,
                    )
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.open_profile(Some(id), window, cx);
                    }))
                }))
        })
        .child(
            actionable(
                menu_row("add-profile", "plus", "Add Profile…", palette),
                palette,
            )
            .on_click(cx.listener(|view, _, window, cx| {
                view.show_profile_picker(PickerMode::Add, window, cx);
            })),
        )
        .child(
            actionable(
                menu_row("guest-window", "guest", "Open Guest Window", palette),
                palette,
            )
            .on_click(cx.listener(|view, _, window, cx| view.open_profile(None, window, cx))),
        )
        .child(profile_divider(palette))
        .child(
            actionable(
                menu_row("manage-profiles", "people", "Manage Profiles…", palette),
                palette,
            )
            .on_click(cx.listener(|view, _, window, cx| {
                view.show_profile_picker(PickerMode::List, window, cx);
            })),
        )
        .child(menu_row(
            "import-profile",
            "import",
            "Import from Chrome or Safari…",
            palette,
        ))
}

fn profile_divider(palette: Palette) -> Div {
    div().h(px(1.)).my(px(11.)).bg(rgb(palette.line))
}

pub(super) fn browser_menu(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tab = browser.tabs.active();
    let on_page = tab.is_some_and(|tab| tab.address != NEW_TAB);
    let bookmarked = tab.is_some_and(|tab| browser.profile.is_bookmarked(&tab.address));
    let pinned = tab.is_some_and(|tab| tab.pinned);
    let mac = cfg!(target_os = "macos");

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
                    tile("new-tab", "plus-square", "New Tab", palette)
                        .cursor_pointer()
                        .hover(move |style| style.bg(rgb(palette.wash)))
                        .on_click(cx.listener(|view, _, window, cx| view.new_tab(window, cx))),
                )
                .child(tile("new-window", "window-plus", "New Window", palette))
                .child(tile("incognito", "eye-off", "Incognito", palette)),
        )
        .child(section(
            "This page",
            palette,
            div()
                .child(zoom_row(palette, cx))
                .child(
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
                        actionable(row, palette).on_click(cx.listener(|view, _, window, cx| {
                            view.toggle_bookmark(cx);
                            view.close_popup(window, cx);
                        }))
                    }),
                )
                .child(
                    menu_row(
                        "pin-tab",
                        "pin",
                        if pinned { "Unpin Tab" } else { "Pin Tab" },
                        palette,
                    )
                    .when_some(tab.map(|tab| tab.id), |row, id| {
                        actionable(row, palette).on_click(cx.listener(
                            move |view, _, window, cx| {
                                view.tabs.toggle_pin(id);
                                view.close_popup(window, cx);
                            },
                        ))
                    }),
                )
                .child(menu_row(
                    "split-view",
                    "split",
                    "Open in Split View",
                    palette,
                ))
                .child(menu_row(
                    "find-page",
                    "document-search",
                    "Find in Page…",
                    palette,
                ))
                .child(menu_row(
                    "translate",
                    "translate",
                    "Translate to Korean",
                    palette,
                ))
                .child(
                    menu_row(
                        "translate-other",
                        "globe",
                        "Translate to Another Language…",
                        palette,
                    )
                    .child(chevron(palette)),
                )
                .child(
                    menu_row("print", "printer", "Print…", palette).when(on_page, |row| {
                        actionable(row, palette).on_click(cx.listener(|view, _, window, cx| {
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
                            actionable(row, palette).on_click(cx.listener(|view, _, window, cx| {
                                view.copy_address(cx);
                                view.close_popup(window, cx);
                            }))
                        }),
                ),
        ))
        .child(section(
            "Browser",
            palette,
            div()
                .child(
                    actionable(
                        menu_row("start-page", "home", "Start Page", palette),
                        palette,
                    )
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.open_url(NEW_TAB.into(), false, window, cx);
                    })),
                )
                .child(
                    actionable(
                        menu_row("bookmarks", "bookmarks-stack", "Bookmarks", palette),
                        palette,
                    )
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.open_builtin("sid://bookmarks", window, cx);
                    })),
                )
                .child(
                    actionable(menu_row("history", "history", "History", palette), palette)
                        .on_click(cx.listener(|view, _, window, cx| {
                            view.open_builtin("sid://history", window, cx);
                        })),
                )
                .child(
                    actionable(
                        menu_row("downloads", "download-circle", "Downloads", palette),
                        palette,
                    )
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.open_builtin("sid://downloads", window, cx);
                    })),
                )
                .child(menu_row(
                    "reading-list",
                    "reading-list",
                    "Reading List",
                    palette,
                ))
                .when_some(tab, |group, tab| {
                    group.child(popup_row(
                        "tab",
                        "copy",
                        "Tab",
                        Popup::Tab(tab.id),
                        palette,
                        cx,
                    ))
                })
                .child(
                    actionable(
                        menu_row("extensions", "extension", "Extensions", palette),
                        palette,
                    )
                    .on_click(cx.listener(|view, _, window, cx| {
                        view.open_builtin("sid://extensions", window, cx);
                    })),
                )
                .child(tabs_layout(browser, palette, cx)),
        ))
        .child(
            div()
                .flex()
                .justify_between()
                .child(
                    footer_button("about-sid", "info", "About Sid", palette)
                        .cursor_pointer()
                        .hover(move |style| style.bg(rgb(palette.wash)))
                        .on_click(cx.listener(|view, _, window, cx| {
                            view.open_builtin("sid://settings/help", window, cx);
                        })),
                )
                .child(
                    footer_button("settings", "gear", "Settings", palette)
                        .cursor_pointer()
                        .hover(move |style| style.bg(rgb(palette.wash)))
                        .on_click(cx.listener(|view, _, window, cx| {
                            view.open_builtin("sid://settings", window, cx);
                        })),
                ),
        )
}

fn section(title: &'static str, palette: Palette, content: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .pl(px(8.))
                .text_size(px(11.))
                .line_height(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(palette.muted))
                .child(title),
        )
        .child(
            content
                .rounded(px(18.))
                .bg(rgb(if palette.dark {
                    0x232327
                } else {
                    palette.canvas
                }))
                .p(px(4.)),
        )
}

fn menu_row(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    palette: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(30.))
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(9.))
        .rounded(px(10.))
        .text_size(px(13.))
        .child(icon(glyph, 16., palette.muted))
        .child(div().flex_1().min_w_0().truncate().child(label))
}

fn actionable(row: Stateful<Div>, palette: Palette) -> Stateful<Div> {
    row.cursor_pointer()
        .hover(move |style| style.bg(rgb(palette.wash)))
}

fn popup_row(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    popup: Popup,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    actionable(menu_row(id, glyph, label, palette), palette)
        .child(chevron(palette))
        .on_click(cx.listener(move |view, _, window, cx| view.toggle_popup(popup, window, cx)))
}

fn chevron(palette: Palette) -> impl IntoElement {
    icon("next", 10., palette.subtle)
}

fn hint(label: &'static str, palette: Palette) -> Div {
    div()
        .flex_none()
        .text_size(px(11.))
        .text_color(rgb(palette.subtle))
        .child(label)
}

fn tile(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    palette: Palette,
) -> Stateful<Div> {
    let tint = accent(palette);
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .h(px(62.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .border_1()
        .border_color(rgba((tint << 8) | 0x55))
        .rounded(px(17.))
        .text_color(rgb(tint))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(icon(glyph, 22., tint))
        .child(div().max_w_full().truncate().child(label))
}

fn zoom_row(palette: Palette, cx: &Context<BrowserWindow>) -> Div {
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
        .child(control("zoom-out", "minus", false))
        .child(
            div()
                .w(px(42.))
                .flex_none()
                .text_center()
                .font_weight(FontWeight::SEMIBOLD)
                .child("100%"),
        )
        .child(control("zoom-in", "plus", false))
        .child(div().w(px(1.)).h(px(20.)).flex_none().bg(rgb(palette.line)))
        .child(control("fullscreen", "expand", true).on_click(cx.listener(
            |view, _, window, cx| {
                view.close_popup(window, cx);
                window.toggle_fullscreen();
            },
        )))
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
                            .on_click(cx.listener(move |view, _, window, cx| {
                                view.profile.horizontal_tabs = horizontal;
                                view.profile.hide_tabs = false;
                                view.save_profile();
                                view.close_popup(window, cx);
                            }))
                    }),
                ),
        )
}

fn footer_button(
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    palette: Palette,
) -> Stateful<Div> {
    let tint = accent(palette);
    div()
        .id(id)
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(8.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(tint))
        .child(icon(glyph, 15., tint))
        .child(label)
}
