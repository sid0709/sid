use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::{
    chrome::popup::{Popup, toolbar},
    icons::icon,
    lively::{ACCENT, Palette},
    window::BrowserWindow,
};

use super::{MENU_BUTTON_GAP, MENU_BUTTON_SIZE, chrome_button, round_button};

const AGENT_WIDTH: f32 = 80.;

pub(super) fn width(browser: &BrowserWindow, compact: bool) -> f32 {
    let buttons = 4. + f32::from(u8::from(browser.shows_download_button()));
    let agent = if compact {
        MENU_BUTTON_SIZE
    } else {
        AGENT_WIDTH
    };
    buttons * (MENU_BUTTON_SIZE + MENU_BUTTON_GAP) + agent
}

pub(super) fn render(
    browser: &BrowserWindow,
    compact: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let shields = toolbar::shields_glyph(browser);
    let buttons = [
        ("extensions-menu", "extension", 17., Popup::Extensions),
        ("shields-menu", shields, 16., Popup::Shields),
        ("profile", "", 22., Popup::Profile),
        ("menu", "menu", 20., Popup::More),
    ];
    div()
        .flex()
        .items_center()
        .gap(px(MENU_BUTTON_GAP))
        .child(
            div()
                .id("agent-mode")
                .h(px(34.))
                .w(px(if compact {
                    MENU_BUTTON_SIZE
                } else {
                    AGENT_WIDTH
                }))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(5.))
                .rounded_full()
                .bg(rgb(ACCENT))
                .text_color(rgb(0xffffff))
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .hover(|style| style.opacity(0.88))
                .child(icon("bolt", 14., 0xffffff))
                .when(!compact, |button| button.child("Agent"))
                .on_click(cx.listener(|view, _, window, cx| view.show_full_agent(window, cx))),
        )
        .when(browser.shows_download_button(), |row| {
            row.child(
                chrome_button("download-circle", MENU_BUTTON_SIZE, palette, true).on_click(
                    cx.listener(|view, _, window, cx| {
                        view.open_builtin("sid://settings/downloads/history", window, cx)
                    }),
                ),
            )
        })
        .children(buttons.map(|(id, glyph, size, popup)| {
            round_button(id, MENU_BUTTON_SIZE, palette, true)
                .when(browser.popup == Some(popup), |button| {
                    button.bg(rgb(palette.wash))
                })
                .child(if popup == Popup::Profile {
                    toolbar::profile_mark(size, browser.profile_id, cx).into_any_element()
                } else {
                    icon(glyph, size, palette.ink).into_any_element()
                })
                .on_click(
                    cx.listener(move |view, _, window, cx| view.toggle_popup(popup, window, cx)),
                )
        }))
}
