mod address;

use browser_core::NavigationCommand;
use gpui::{Context, Div, FontWeight, Stateful, Window, div, prelude::*, px, rgb};

use crate::{
    chrome::{
        self,
        popup::{Popup, toolbar as popup_toolbar},
    },
    icons::icon,
    lively::Palette,
    window::BrowserWindow,
};

pub(crate) const HEIGHT: f32 = 56.;
pub(crate) const CLOSE_BUTTON_SIZE: f32 = 24.;
pub(crate) const MENU_BUTTON_SIZE: f32 = 34.;
pub(crate) const MENU_BUTTON_GAP: f32 = 2.;

pub(crate) fn trailing_inset(horizontal: bool) -> f32 {
    if horizontal { 14. } else { 8. }
}

pub(crate) fn round_button(
    id: &'static str,
    diameter: f32,
    palette: Palette,
    enabled: bool,
) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex_none()
        .size(px(diameter))
        .flex()
        .items_center()
        .justify_center()
        .rounded_full();
    if enabled {
        base.cursor_pointer()
            .hover(move |style| style.bg(rgb(palette.wash)))
            .active(move |style| style.bg(rgb(palette.line)))
    } else {
        base
    }
}

pub(crate) fn chrome_button(
    glyph: &'static str,
    size: f32,
    palette: Palette,
    enabled: bool,
) -> Stateful<Div> {
    round_button(glyph, size, palette, enabled).child(icon(
        glyph,
        15.,
        if enabled { palette.ink } else { palette.subtle },
    ))
}

pub(crate) fn render(
    browser: &BrowserWindow,
    page_width: f32,
    horizontal: bool,
    rail_width: f32,
    palette: Palette,
    window: &Window,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let hidden_tabs = !horizontal && browser.profile.hide_tabs;
    let inset = if hidden_tabs {
        chrome::window_inset(window)
    } else {
        0.
    };
    let compact = page_width < 660.;
    let padding = if horizontal { 12. } else { 4. };
    let chrome_side = if hidden_tabs { inset + 140. } else { 106. };
    let trailing_width = if compact { 150. } else { 230. };
    let available = page_width - padding - 8. - 16. - chrome_side - trailing_width;
    let address_width = (window.viewport_size().width.to_f64() as f32 * 0.46)
        .clamp(260., if horizontal { 640. } else { 560. })
        .min(available.max(94.));
    let nav = navigation(browser, hidden_tabs, inset, palette, cx);
    let trailing = trailing(browser, compact, palette, cx);
    div()
        .id("page-bar")
        .w_full()
        .h(px(HEIGHT))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(if rail_width > 0. { 4. } else { padding }))
        .pr(px(trailing_inset(horizontal)))
        .child(
            div()
                .flex()
                .items_center()
                .flex_1()
                .min_w(px(chrome_side))
                .child(nav),
        )
        .child(address::render(browser, address_width, palette, window, cx))
        .child(
            div()
                .flex()
                .justify_end()
                .flex_1()
                .min_w(px(trailing_width))
                .child(trailing),
        )
}

fn navigation(
    browser: &BrowserWindow,
    hidden: bool,
    inset: f32,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let nav = browser
        .tabs
        .active()
        .map(|tab| tab.navigation)
        .unwrap_or_default();
    div()
        .flex()
        .items_center()
        .gap(px(2.))
        .when(hidden, |row| {
            row.child(chrome::drag_region(inset)).child(
                chrome_button("rail", 34., palette, true)
                    .on_click(cx.listener(|view, _, _, cx| view.toggle_rail(cx))),
            )
        })
        .child(chrome_button("back", 34., palette, nav.can_go_back).when(
            nav.can_go_back,
            |button| {
                button.on_click(cx.listener(|view, _, _, _| view.command(NavigationCommand::Back)))
            },
        ))
        .child(
            chrome_button("forward", 34., palette, nav.can_go_forward).when(
                nav.can_go_forward,
                |button| {
                    button.on_click(
                        cx.listener(|view, _, _, _| view.command(NavigationCommand::Forward)),
                    )
                },
            ),
        )
        .child(
            chrome_button(
                if nav.loading { "close" } else { "reload" },
                34.,
                palette,
                true,
            )
            .on_click(cx.listener(|view, _, _, _| view.reload(true))),
        )
}

fn trailing(
    browser: &BrowserWindow,
    compact: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let popup = browser.popup;
    div()
        .flex()
        .items_center()
        .gap(px(MENU_BUTTON_GAP))
        .child(
            div()
                .id("agent-mode")
                .h(px(34.))
                .px(px(11.))
                .flex_none()
                .flex()
                .items_center()
                .gap(px(5.))
                .rounded_full()
                .bg(rgb(crate::lively::ACCENT))
                .text_color(rgb(0xffffff))
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .hover(|style| style.opacity(0.88))
                .child(icon("bolt", 14., 0xffffff))
                .child("Agent")
                .on_click(cx.listener(|view, _, window, cx| view.show_full_agent(window, cx))),
        )
        .when(!compact, |row| {
            row.when(browser.profile.show_home_button, |row| {
                row.child(
                    chrome_button("home", 34., palette, true)
                        .on_click(cx.listener(|view, _, window, cx| view.open_home(window, cx))),
                )
            })
            .when(browser.profile.show_download_button, |row| {
                row.child(
                    chrome_button("download-circle", 34., palette, true).on_click(cx.listener(
                        |view, _, window, cx| {
                            view.open_builtin("sid://settings/downloads/history", window, cx)
                        },
                    )),
                )
            })
            .child(
                chrome_button("extension", 34., palette, true).on_click(cx.listener(
                    |view, _, window, cx| {
                        view.open_builtin("sid://settings/extensions", window, cx)
                    },
                )),
            )
            .child(chrome_button("shield", 34., palette, true).on_click(
                cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Site, window, cx)),
            ))
        })
        .child(
            round_button("profile", MENU_BUTTON_SIZE, palette, true)
                .when(popup == Some(Popup::Profile), |button| {
                    button.bg(rgb(palette.wash))
                })
                .child(popup_toolbar::profile_mark(22., browser.profile_id, cx))
                .on_click(
                    cx.listener(|view, _, window, cx| {
                        view.toggle_popup(Popup::Profile, window, cx)
                    }),
                ),
        )
        .child(
            round_button("menu", MENU_BUTTON_SIZE, palette, true)
                .when(popup == Some(Popup::More), |button| {
                    button.bg(rgb(palette.wash))
                })
                .child(icon("menu", 20., palette.ink))
                .on_click(
                    cx.listener(|view, _, window, cx| view.toggle_popup(Popup::More, window, cx)),
                ),
        )
}

pub(crate) fn close_button(palette: Palette) -> Stateful<Div> {
    round_button("close-tab", CLOSE_BUTTON_SIZE, palette, true).child(icon(
        "close",
        11.,
        palette.muted,
    ))
}
