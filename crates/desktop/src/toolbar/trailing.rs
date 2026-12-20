use design_tokens::Fills;
use gpui::{AnyElement, Context, Div, div, prelude::*, px, rgb};

use crate::{
    chrome::popup::{Popup, toolbar},
    chrome::{BarLayout, PRIVATE_BADGE_WIDTH, private_badge},
    hint::hint,
    icons::icon,
    lively::{ACCENT, Palette},
    window::BrowserWindow,
};

use super::{MENU_BUTTON_GAP, MENU_BUTTON_SIZE, chrome_button, round_button};

/// The line before the profile's button, with 4 px each side.
const DIVIDER_ROOM: f32 = 9.;
/// The profile's mark in its button, and the letters on it: a disc of the profile's colour with no
/// ring round it, 2 px in from each side of the button, which is as tall as the buttons beside it.
const PROFILE_MARK: f32 = MENU_BUTTON_SIZE - 4.;
const PROFILE_TEXT: f32 = 11.;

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

/// The round buttons shown before the menu, in order. Beside the sidebar, which has a card for
/// what plays, the list of what plays is for when more than one page has media.
fn shown(browser: &BrowserWindow, layout: BarLayout) -> Vec<Button> {
    let chosen = browser.profile.preferences.toolbar;
    let media = if layout == BarLayout::Side {
        browser.media_tabs.len() > 1
    } else {
        !browser.media_tabs.is_empty()
    };
    [
        (media, Button::Menu(Popup::Media)),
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
fn buttons(browser: &BrowserWindow, layout: BarLayout) -> Vec<Button> {
    let mut buttons = shown(browser, layout);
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

/// Whether a line stands before the profile's button, which is the last of `buttons`: it sets the
/// person's own button apart from the tools before it. Where the profile's is the first button,
/// there is nothing to set it apart from.
fn profile_divided(buttons: &[Button]) -> bool {
    buttons
        .iter()
        .position(|button| *button == Button::Menu(Popup::Profile))
        .is_some_and(|at| at > 0)
}

/// What the line before the profile's button adds to the row: its room, and the gap after it.
const PROFILE_DIVIDER_WIDTH: f32 = DIVIDER_ROOM + MENU_BUTTON_GAP;

/// How much room the line before the profile's button takes, which the buttons before it are that
/// much farther from the menu button's: nothing where there is no such line.
pub(crate) fn profile_line(browser: &BrowserWindow, layout: BarLayout) -> f32 {
    if profile_divided(&buttons(browser, layout)) {
        PROFILE_DIVIDER_WIDTH
    } else {
        0.
    }
}

/// How far the download button's middle is from the menu button's, in points, for the list of
/// downloads to hang from it: the buttons after it, the line before the profile's, and the private
/// badge, stand between.
pub(crate) fn downloads_offset(browser: &BrowserWindow, layout: BarLayout) -> Option<f32> {
    let buttons = buttons(browser, layout);
    let at = buttons
        .iter()
        .position(|button| *button == Button::Downloads)?;
    let badge = if browser.kind.is_private() && layout.badge_after() {
        PRIVATE_BADGE_WIDTH + MENU_BUTTON_GAP
    } else {
        0.
    };
    let line = if profile_divided(&buttons) {
        PROFILE_DIVIDER_WIDTH
    } else {
        0.
    };
    Some((buttons.len() - at) as f32 * (MENU_BUTTON_SIZE + MENU_BUTTON_GAP) + badge + line)
}

/// How wide the buttons at the row's end are. The agent is not among them: its chip stands inside
/// the address (`address::agent_chip`), and the sidebar has its card.
pub(super) fn width(browser: &BrowserWindow, layout: BarLayout) -> f32 {
    let stride = MENU_BUTTON_SIZE + MENU_BUTTON_GAP;
    // The chosen buttons and the menu.
    let chosen = buttons(browser, layout);
    let mut width = (chosen.len() as f32 + 1.) * stride - MENU_BUTTON_GAP;
    if profile_divided(&chosen) {
        width += PROFILE_DIVIDER_WIDTH;
    }
    if browser.kind.is_private() && layout.badge_after() {
        width += PRIVATE_BADGE_WIDTH + MENU_BUTTON_GAP;
    }
    width
}

pub(super) fn render(
    browser: &BrowserWindow,
    layout: BarLayout,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let fills = Fills::of(palette.dark);
    // The profile's button, which is the last of them, has a line before it that sets it apart from
    // the tools.
    let list = buttons(browser, layout);
    let divided = profile_divided(&list);
    let (tools, profile) = list.split_at(list.len() - usize::from(divided));
    let button = |button: Button| tool_button(browser, button, palette, cx);
    div()
        .flex()
        .items_center()
        .gap(px(MENU_BUTTON_GAP))
        .children(tools.iter().copied().map(&button))
        .when(divided, |row| row.child(divider(fills)))
        .children(profile.iter().copied().map(&button))
        .when(browser.kind.is_private() && layout.badge_after(), |row| {
            row.child(private_badge(browser.kind, palette))
        })
        .child(
            round_button("menu", MENU_BUTTON_SIZE, palette, true)
                .when(browser.popup == Some(Popup::More), |button| {
                    button.bg(fills.ghost)
                })
                .child(icon("menu-dots", 18., palette.icon))
                // Where the button is, for what opens from a row of its menu to hang from it.
                .child(browser.popup_openers.mark(Popup::More))
                .on_click(
                    cx.listener(|view, _, window, cx| view.toggle_popup(Popup::More, window, cx)),
                ),
        )
}

/// The button of the row for `button`.
fn tool_button(
    browser: &BrowserWindow,
    button: Button,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (glyph, address) = match button {
        Button::Extension(index) => {
            return crate::window::extensions::button(browser, index, palette, cx);
        }
        Button::Downloads => return super::download_ring::button(browser, palette, cx),
        Button::Menu(Popup::Profile) => return profile_button(browser, palette, cx),
        Button::Menu(popup) => return menu_button(browser, popup, palette, cx),
        Button::Bookmarks => ("menu-bookmark", "sid://settings/bookmarks"),
        Button::History => ("menu-history", "sid://settings/history"),
        Button::Share => ("external", ""),
    };
    chrome_button(glyph, MENU_BUTTON_SIZE, palette, true)
        .on_click(cx.listener(move |view, _, window, cx| {
            if button == Button::Share {
                view.share_page(window, cx);
            } else {
                view.open_builtin(address, window, cx);
            }
        }))
        .into_any_element()
}

/// The button of one of the menus the row opens: the extensions', the shields', the reading
/// list's, and the list of what plays.
fn menu_button(
    browser: &BrowserWindow,
    popup: Popup,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let fills = Fills::of(palette.dark);
    let (id, glyph) = match popup {
        Popup::Extensions => ("extensions-menu", "menu-puzzle"),
        Popup::Shields => ("shields-menu", ""),
        Popup::ReadingList => ("reading-list-menu", "menu-reading"),
        _ => ("media-menu", "media"),
    };
    let shields = popup == Popup::Shields;
    let blocking = shields && browser.blocks_on_page(cx);
    round_button(id, MENU_BUTTON_SIZE, palette, true)
        .when(browser.popup == Some(popup), |button| {
            button.bg(fills.ghost)
        })
        .child(if shields {
            shield_glyph(blocking, palette).into_any_element()
        } else {
            icon(glyph, 17., palette.icon).into_any_element()
        })
        .when(shields && browser.popup.is_none(), |button| {
            button.tooltip(hint(
                shield_hint(blocking),
                browser.viewport.overlay_cell(),
                palette.dark,
            ))
        })
        .on_click(cx.listener(move |view, _, window, cx| view.toggle_popup(popup, window, cx)))
        .into_any_element()
}

/// What the shields' button says when it is pointed at.
fn shield_hint(blocking: bool) -> &'static str {
    if blocking {
        "Ads and trackers are blocked on this site"
    } else {
        "Ads and trackers are not blocked here"
    }
}

/// The profile's button. It has no wash of its own: its mark, a disc of the profile's colour,
/// says enough.
fn profile_button(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let name = browser.profile_name(cx);
    let mark = toolbar::profile_avatar(PROFILE_MARK, PROFILE_TEXT, browser.profile_id, &name, cx);
    round_button("profile", MENU_BUTTON_SIZE, palette, false)
        .rounded_full()
        .cursor_pointer()
        .child(mark)
        .when(browser.received_tab_count() > 0, |button| {
            button.relative().child(
                div()
                    .absolute()
                    .top(px(3.))
                    .right(px(3.))
                    .size(px(7.))
                    .rounded_full()
                    .bg(rgb(ACCENT)),
            )
        })
        .on_click(cx.listener(|view, _, window, cx| view.toggle_popup(Popup::Profile, window, cx)))
        .into_any_element()
}

/// A line of the row, with 4 px each side: it sets one part of the row apart from the next.
fn divider(fills: Fills) -> Div {
    div()
        .flex_none()
        .w(px(DIVIDER_ROOM))
        .flex()
        .items_center()
        .justify_center()
        .child(div().w(px(1.)).h(px(18.)).bg(fills.divider_toolbar))
}

/// The shields' glyph: an outline guard like the extensions' puzzle beside it, 17 across in the
/// ink of the row's icons, with its check while it blocks on the site and struck through, in the
/// second ink, while nothing is blocked there.
fn shield_glyph(blocking: bool, palette: Palette) -> gpui::Svg {
    if blocking {
        icon("guard", 17., palette.icon)
    } else {
        icon("guard-off", 17., palette.muted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profiles_mark_is_a_disc_two_points_in_from_its_button() {
        assert_eq!(PROFILE_MARK, 28.);
        assert_eq!(MENU_BUTTON_SIZE - PROFILE_MARK, 4.);
    }

    #[test]
    fn a_line_sets_the_profiles_button_apart_from_the_tools_before_it() {
        let tools = [
            Button::Menu(Popup::Extensions),
            Button::Menu(Popup::Shields),
        ];
        let mut all = tools.to_vec();
        all.push(Button::Menu(Popup::Profile));
        assert!(profile_divided(&all));
        // Without a profile button there is nothing to set apart, nor where it stands alone.
        assert!(!profile_divided(&tools));
        assert!(!profile_divided(&[Button::Menu(Popup::Profile)]));
        assert!(!profile_divided(&[]));
    }

    #[test]
    fn the_line_before_the_profile_takes_its_room_and_one_gap_more() {
        // [shield] gap [line] gap [profile], where [shield] gap [profile] stood.
        let before = 2. * MENU_BUTTON_SIZE + MENU_BUTTON_GAP;
        let after = 2. * MENU_BUTTON_SIZE + 2. * MENU_BUTTON_GAP + DIVIDER_ROOM;
        assert_eq!(after - before, PROFILE_DIVIDER_WIDTH);
    }
}
