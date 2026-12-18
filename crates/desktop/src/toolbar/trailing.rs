use design_tokens::{Fills, Tokens, shadow};
use gpui::{AnyElement, Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use crate::{
    chrome::popup::{Popup, toolbar},
    chrome::{BarLayout, PRIVATE_BADGE_WIDTH, private_badge, text_width},
    hint::hint,
    icons::icon,
    lively::{ACCENT, Palette},
    locale::t,
    sidebar::Pulse,
    window::BrowserWindow,
};

use super::{MENU_BUTTON_GAP, MENU_BUTTON_SIZE, chrome_button, round_button};

/// The line between the agent's button and the buttons after it, and the one before the profile's
/// button, with 4 px each side.
const DIVIDER_ROOM: f32 = 9.;
/// The profile's mark in its button, and the letters on it. With the ring the canvas puts round
/// it, the mark and its ring fill the button, which is as tall as the buttons beside it.
const PROFILE_MARK: f32 = toolbar::mark_in(MENU_BUTTON_SIZE);
const PROFILE_TEXT: f32 = 10.;
/// The agent's mark in the button, and what the button has round it: 5 px before the mark, 8 px
/// between the mark and the word, 12 px after.
const MARK: f32 = 22.;
const MARK_INSET: f32 = 5.;
const MARK_GAP: f32 = 8.;
const WORD_INSET: f32 = 12.;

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
/// there is nothing to set it apart from (the agent's line, if any, stands before it).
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

/// Whether the row has the agent's button: the sidebar, where there is one, has the agent's own.
fn shows_agent(browser: &BrowserWindow, layout: BarLayout) -> bool {
    layout != BarLayout::Side && browser.uses_ai() && browser.profile.preferences.toolbar.agent
}

/// The word on the agent's button: its name while it is idle, what it is doing when it is not.
fn agent_word(browser: &BrowserWindow) -> String {
    t(match browser.sidebar.pulse() {
        Pulse::Idle => "Agent",
        Pulse::Working => "Working",
        Pulse::NeedsYou => "Needs you",
    })
    .to_owned()
}

/// How wide the agent's button is: the mark alone when the toolbar is short of room, else the
/// mark and the word.
fn agent_width(browser: &BrowserWindow, compact: bool) -> f32 {
    if compact {
        MENU_BUTTON_SIZE
    } else {
        // A little more than the word's estimate, in the weight the button gives it.
        MARK_INSET + MARK + MARK_GAP + text_width(&agent_word(browser), 14.) * 1.08 + WORD_INSET
    }
}

pub(super) fn width(browser: &BrowserWindow, compact: bool, layout: BarLayout) -> f32 {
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
    if shows_agent(browser, layout) {
        width += 2. * MENU_BUTTON_GAP + DIVIDER_ROOM + agent_width(browser, compact);
    }
    width
}

pub(super) fn render(
    browser: &BrowserWindow,
    compact: bool,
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
        .when(shows_agent(browser, layout), |row| {
            row.child(agent_button(browser, compact, palette, cx))
                .child(divider(fills))
        })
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
            shield_tile(blocking).into_any_element()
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

/// The profile's button. The canvas gives it no wash of its own: its mark has a ring that says
/// enough. The mark with its ring is as tall as the buttons beside it.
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
        .child(toolbar::ringed(mark, browser.profile_id, cx))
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

/// The agent's button, as the canvas draws it: a field with the agent's mark and a word. A press
/// opens the agent's panel, or sends what is typed in the address to the agent.
fn agent_button(
    browser: &BrowserWindow,
    compact: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let (fills, tokens) = (Fills::of(palette.dark), Tokens::of(palette.dark));
    let open = browser.sidebar.open;
    div()
        .id("agent-mode")
        .h(px(MENU_BUTTON_SIZE))
        .w(px(agent_width(browser, compact)))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(MARK_GAP))
        .pl(px(MARK_INSET))
        .rounded(design_tokens::toolbar::AGENT_RADIUS)
        .when(open, |button| {
            button.bg(tokens.card).shadow(shadow(tokens.chosen_edge))
        })
        .when(!open, |button| button.bg(fills.field))
        .text_color(rgb(palette.ink))
        .text_size(px(14.))
        .line_height(px(20.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .child(design_ui::agent_mark(px(MARK), 0.))
        .when(!compact, |button| button.child(agent_word(browser)))
        .tooltip(hint(
            t(if open {
                "Hide the agent"
            } else {
                "Open the agent"
            }),
            browser.viewport.overlay_cell(),
            palette.dark,
        ))
        .on_click(cx.listener(|view, _, window, cx| view.ask_from_toolbar(window, cx)))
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

/// The shields' button as the canvas draws an extension that blocks what tracks: a tile of ink, 20
/// across and 6 round, with a shield on it, and fainter where nothing is blocked.
fn shield_tile(blocking: bool) -> Div {
    div()
        .flex_none()
        .size(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .bg(rgb(0x15110C))
        .when(!blocking, |tile| tile.opacity(0.45))
        .child(icon("menu-shield", 14., 0xFFFFFF))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profiles_mark_leaves_its_button_room_for_the_ring() {
        assert_eq!(PROFILE_MARK, 24.);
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
        // Without a profile button there is nothing to set apart, and where it stands alone the
        // agent's line, if there is one, is the one before it.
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
