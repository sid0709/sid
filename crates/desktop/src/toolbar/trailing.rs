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

/// A round button the person chose for the toolbar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Button {
    Downloads,
    Bookmarks,
    History,
    Share,
    /// The `n`th extension the person pinned (`window::extensions`).
    Extension(usize),
    Menu(Popup),
}

/// The round buttons shown before the menu, in order.
fn shown(browser: &BrowserWindow) -> Vec<Button> {
    let chosen = browser.profile.preferences.toolbar;
    [
        (!browser.media_tabs.is_empty(), Button::Menu(Popup::Media)),
        (browser.shows_download_button(), Button::Downloads),
        (chosen.bookmarks, Button::Bookmarks),
        (chosen.history, Button::History),
        (chosen.reading_list, Button::Menu(Popup::ReadingList)),
        (chosen.share, Button::Share),
        (chosen.extensions, Button::Menu(Popup::Extensions)),
        (chosen.shields, Button::Menu(Popup::Shields)),
        (!browser.kind.is_private(), Button::Menu(Popup::Profile)),
    ]
    .into_iter()
    .filter_map(|(show, button)| show.then_some(button))
    .collect()
}

/// The round buttons before the menu with the extensions the person pinned among them, which
/// stand before the menu of extensions, as in Chrome.
fn buttons(browser: &BrowserWindow) -> Vec<Button> {
    let mut buttons = shown(browser);
    let pinned = browser.extension_bar.pinned().len();
    let at = [Popup::Extensions, Popup::Shields, Popup::Profile]
        .into_iter()
        .find_map(|popup| {
            buttons
                .iter()
                .position(|button| *button == Button::Menu(popup))
        })
        .unwrap_or(buttons.len());
    buttons.splice(at..at, (0..pinned).map(Button::Extension));
    buttons
}

/// How far the download button's middle is from the menu button's, in points, for the list of
/// downloads to hang from it: the buttons after it, and the private badge, stand between.
pub(crate) fn downloads_offset(browser: &BrowserWindow, horizontal: bool) -> Option<f32> {
    let buttons = buttons(browser);
    let at = buttons
        .iter()
        .position(|button| *button == Button::Downloads)?;
    let badge = if browser.kind.is_private() && horizontal {
        PRIVATE_BADGE_WIDTH + MENU_BUTTON_GAP
    } else {
        0.
    };
    Some((buttons.len() - at) as f32 * (MENU_BUTTON_SIZE + MENU_BUTTON_GAP) + badge)
}

fn shows_agent(browser: &BrowserWindow) -> bool {
    browser.uses_ai() && browser.profile.preferences.toolbar.agent
}

pub(super) fn width(browser: &BrowserWindow, compact: bool, horizontal: bool) -> f32 {
    let stride = MENU_BUTTON_SIZE + MENU_BUTTON_GAP;
    // The chosen buttons and the menu.
    let buttons = buttons(browser).len() as f32 + 1.;
    let mut width = buttons * stride - MENU_BUTTON_GAP;
    if browser.kind.is_private() && horizontal {
        width += PRIVATE_BADGE_WIDTH + MENU_BUTTON_GAP;
    }
    if shows_agent(browser) {
        width += MENU_BUTTON_GAP
            + if compact {
                MENU_BUTTON_SIZE
            } else {
                AGENT_WIDTH
            };
    }
    width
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
    div()
        .flex()
        .items_center()
        .gap(px(MENU_BUTTON_GAP))
        .when(shows_agent(browser), |row| {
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
        .children(buttons(browser).into_iter().map(|button| {
            let page = match button {
                Button::Extension(index) => {
                    return crate::window::extensions::button(browser, index, palette, cx);
                }
                Button::Downloads => return super::download_ring::button(browser, palette, cx),
                Button::Bookmarks => ("bookmarks-stack", "sid://settings/bookmarks"),
                Button::History => ("history", "sid://settings/history"),
                Button::Share => ("external", ""),
                Button::Menu(popup) => {
                    let (id, glyph, size) = match popup {
                        Popup::Extensions => ("extensions-menu", "extension", 17.),
                        Popup::Shields => ("shields-menu", shield, 17.),
                        Popup::ReadingList => ("reading-list-menu", "reading-list", 17.),
                        Popup::Media => ("media-menu", "media", 17.),
                        _ => ("profile", "", 22.),
                    };
                    return round_button(id, MENU_BUTTON_SIZE, palette, true)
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
                            popup == Popup::Profile && browser.received_tab_count() > 0,
                            |button| {
                                button.relative().child(
                                    div()
                                        .absolute()
                                        .top(px(3.))
                                        .right(px(3.))
                                        .size(px(7.))
                                        .rounded_full()
                                        .bg(rgb(ACCENT)),
                                )
                            },
                        )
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
                        .into_any_element();
                }
            };
            let (glyph, address) = page;
            chrome_button(glyph, MENU_BUTTON_SIZE, palette, true)
                .on_click(cx.listener(move |view, _, window, cx| {
                    if button == Button::Share {
                        view.share_page(window, cx);
                    } else {
                        view.open_builtin(address, window, cx);
                    }
                }))
                .into_any_element()
        }))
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
