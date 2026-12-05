use gpui::{Context, Div, FontWeight, div, prelude::*, px, rgb};

use crate::{
    chrome::popup::{Popup, toolbar},
    chrome::{PRIVATE_BADGE_WIDTH, private_badge},
    controls::Tones,
    hint::hint,
    icons::icon,
    lively::{ACCENT, Palette},
    window::BrowserWindow,
};

use super::{MENU_BUTTON_GAP, MENU_BUTTON_SIZE, chrome_button, round_button};

const AGENT_WIDTH: f32 = 80.;

pub(super) fn width(browser: &BrowserWindow, compact: bool, horizontal: bool) -> f32 {
    let stride = MENU_BUTTON_SIZE + MENU_BUTTON_GAP;
    let buttons = 3. + f32::from(u8::from(browser.shows_download_button()));
    if !browser.uses_ai() {
        buttons * stride - MENU_BUTTON_GAP
            + if browser.kind.is_private() && horizontal {
                PRIVATE_BADGE_WIDTH + MENU_BUTTON_GAP
            } else {
                0.
            }
    } else {
        (buttons + 1.) * stride
            + if compact {
                MENU_BUTTON_SIZE
            } else {
                AGENT_WIDTH
            }
    }
}

pub(super) fn render(
    browser: &BrowserWindow,
    compact: bool,
    horizontal: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let tones = Tones::of(palette);
    let blocking = browser.blocks_on_page(cx);
    let (shield, shield_ink) = if blocking {
        ("checkmark-shield", palette.ink)
    } else {
        ("shield-slash", tones.ink_tertiary)
    };
    let shield_hint = if blocking {
        "Ads and trackers are blocked on this site"
    } else {
        "Ads and trackers are not blocked here"
    };
    let buttons = [
        ("extensions-menu", "extension", 17., Popup::Extensions),
        ("shields-menu", shield, 17., Popup::Shields),
        ("profile", "", 22., Popup::Profile),
    ];
    div()
        .flex()
        .items_center()
        .gap(px(MENU_BUTTON_GAP))
        .when(browser.uses_ai(), |row| {
            row.child(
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
        })
        .when(browser.shows_download_button(), |row| {
            row.child(
                chrome_button("download-circle", MENU_BUTTON_SIZE, palette, true).on_click(
                    cx.listener(|view, _, window, cx| {
                        view.open_builtin("sid://settings/downloads/history", window, cx)
                    }),
                ),
            )
        })
        .children(
            buttons
                .into_iter()
                .filter(|(_, _, _, popup)| *popup != Popup::Profile || !browser.kind.is_private())
                .map(|(id, glyph, size, popup)| {
                    round_button(id, MENU_BUTTON_SIZE, palette, true)
                        .when(browser.popup == Some(popup), |button| {
                            button.bg(rgb(palette.wash))
                        })
                        .child(if popup == Popup::Profile {
                            toolbar::profile_mark(size, browser.profile_id, cx).into_any_element()
                        } else if popup == Popup::Shields {
                            icon(glyph, size, shield_ink).into_any_element()
                        } else {
                            icon(glyph, size, palette.ink).into_any_element()
                        })
                        .when(
                            popup == Popup::Shields && browser.popup.is_none(),
                            |button| {
                                button.tooltip(hint(
                                    shield_hint,
                                    browser.viewport.overlay_cell(),
                                    tones.dark,
                                ))
                            },
                        )
                        .on_click(cx.listener(move |view, _, window, cx| {
                            view.toggle_popup(popup, window, cx)
                        }))
                }),
        )
        .when(browser.kind.is_private() && horizontal, |row| {
            row.child(private_badge(browser.kind, palette))
        })
        .child(
            round_button("menu", MENU_BUTTON_SIZE, palette, true)
                .when(browser.popup == Some(Popup::More), |button| {
                    button.bg(rgb(palette.wash))
                })
                .child(icon("menu", 20., palette.ink))
                .on_click(
                    cx.listener(|view, _, window, cx| view.toggle_popup(Popup::More, window, cx)),
                ),
        )
}
