//! The split view's button, which stands after the navigation, before the address, as Chrome's
//! does. A press splits the page in front with a new tab beside it, at once; where the page is in
//! a split view the button is drawn in the accent with a line under it, and a press opens the
//! menu that trades the two sides or separates them.

use browser_core::Tab;
use design_tokens::Fills;
use gpui::{Context, Div, Stateful, div, prelude::*, px, rgb};

use super::{MENU_BUTTON_SIZE, round_button_with};
use crate::{
    chrome::{self, popup::Popup},
    hint::hint,
    icons::icon,
    lively::Palette,
    locale::t,
    window::BrowserWindow,
};

/// The glyph across: as wide as the arrows of the row's start, which are 18.
const GLYPH: f32 = 18.;
/// The line under the glyph while the page is in a split view: how wide and how tall it is, and
/// how far from the button's bottom edge.
const LINE_WIDTH: f32 = 12.;
const LINE_HEIGHT: f32 = 2.;
const LINE_INSET: f32 = 3.;

/// What a press on the button does for the page in front.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Press {
    /// Splits the page with a new tab beside it.
    Split,
    /// Opens the menu of the split view the page is in.
    Menu,
    /// The page cannot be split: it is pinned, or there is none.
    Nothing,
}

/// What a press does for `tab`, the page in front, which is in a split view if `paired`.
pub(crate) fn press(tab: Option<&Tab>, paired: bool) -> Press {
    match tab {
        Some(_) if paired => Press::Menu,
        Some(tab) if !tab.pinned => Press::Split,
        _ => Press::Nothing,
    }
}

/// What the button says when it is pointed at.
fn tip(press: Press) -> &'static str {
    match press {
        Press::Menu => "Split view options",
        Press::Split | Press::Nothing => "Open in split view",
    }
}

pub(super) fn button(
    browser: &BrowserWindow,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    let active = browser.tabs.active();
    let id = active.map(|tab| tab.id);
    let paired = id.is_some_and(|id| browser.tabs.split_partner(id).is_some());
    let press = press(active, paired);
    let accent = chrome::accent(palette);
    let ink = match press {
        Press::Menu => accent,
        Press::Split => palette.icon,
        Press::Nothing => palette.disabled,
    };
    let menu = id.map(Popup::SplitView);
    round_button_with(
        "split-view-button",
        MENU_BUTTON_SIZE,
        design_tokens::toolbar::NAV_RADIUS.into(),
        palette,
        press != Press::Nothing,
    )
    .relative()
    .when(menu.is_some() && browser.popup == menu, |button| {
        button.bg(fills.ghost)
    })
    .child(icon("split-view", GLYPH, ink))
    .when(press == Press::Menu, |button| {
        button.child(
            div()
                .absolute()
                .bottom(px(LINE_INSET))
                .left(px((MENU_BUTTON_SIZE - LINE_WIDTH) / 2.))
                .w(px(LINE_WIDTH))
                .h(px(LINE_HEIGHT))
                .rounded(px(LINE_HEIGHT / 2.))
                .bg(rgb(accent)),
        )
    })
    // Where the button is, for the menu that opens from it to hang from it.
    .when_some(menu.filter(|_| press == Press::Menu), |button, popup| {
        button.child(browser.popup_openers.mark(popup))
    })
    .when(
        press != Press::Nothing && browser.popup.is_none(),
        |button| {
            button.tooltip(hint(
                t(tip(press)),
                browser.viewport.overlay_cell(),
                palette.dark,
            ))
        },
    )
    .on_click(cx.listener(|view, _, window, cx| view.press_split_button(window, cx)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tabs of a window with one page in front, pinned or not.
    fn window_with_a_page(pinned: bool) -> browser_core::Tabs {
        let mut tabs = browser_core::Tabs::default();
        tabs.open_page(browser_core::NEW_TAB.into(), String::new(), pinned);
        tabs
    }

    #[test]
    fn a_page_that_is_not_split_is_split_at_once_by_a_press() {
        let tabs = window_with_a_page(false);
        assert_eq!(press(tabs.active(), false), Press::Split);
    }

    #[test]
    fn a_page_in_a_split_view_opens_its_menu() {
        let tabs = window_with_a_page(false);
        assert_eq!(press(tabs.active(), true), Press::Menu);
    }

    #[test]
    fn a_pinned_page_and_no_page_cannot_be_split() {
        let tabs = window_with_a_page(true);
        assert_eq!(press(tabs.active(), false), Press::Nothing);
        assert_eq!(press(None, false), Press::Nothing);
    }

    #[test]
    fn the_tip_says_what_a_press_does() {
        assert_eq!(tip(Press::Split), "Open in split view");
        assert_eq!(tip(Press::Menu), "Split view options");
    }
}
