//! The panels the sidebar draws itself (`Popup::in_rail`), and where each hangs: from what opens
//! it, under it, or above the foot when it opens from there.

use design_tokens::rail;

use super::*;

/// Where the parts of the sidebar are, for the panels that hang from them.
#[derive(Clone, Copy)]
pub(super) struct Hang {
    /// Where the controls at the top end: the search of tabs hangs under them.
    pub(super) controls_end: f32,
    /// How far down the favorites start.
    pub(super) favorites_start: f32,
    /// How many lines of favorites there are, the one with the tile that pins another included.
    pub(super) favorite_lines: usize,
}

impl Hang {
    pub(super) fn of(browser: &BrowserWindow, controls_end: f32, favorites_start: f32) -> Self {
        let pinned = browser.tabs.visible().filter(|tab| tab.pinned).count();
        Self {
            controls_end,
            favorites_start,
            favorite_lines: (pinned + 1).div_ceil(4),
        }
    }

    /// How far down the favorites end.
    fn favorites_end(self) -> f32 {
        let lines = self.favorite_lines as f32;
        self.favorites_start
            + lines * f32::from(rail::FAVORITE_HEIGHT)
            + (lines - 1.) * f32::from(rail::FAVORITE_GAP)
    }

    /// How far down the row with the space's name ends: after the favorites, the room between the
    /// parts, the list's own padding, and the row.
    fn space_end(self) -> f32 {
        self.favorites_end() + f32::from(rail::GAP) + 2. + f32::from(rail::SPACE_HEIGHT)
    }
}

/// How far down a panel starts, when it hangs from something at the top of the sidebar: the search
/// of tabs from the controls, the spaces from the row with the space's name, and the panel that
/// pins a favorite from the favorites, each right under what has the button that opens it. The
/// others open from the foot, and sit above it.
pub(super) fn panel_top(popup: Popup, hang: Hang) -> Option<f32> {
    match popup {
        Popup::TabSearch => Some(hang.controls_end + PANEL_GAP),
        Popup::Workspaces => Some(hang.space_end() + PANEL_GAP),
        Popup::AddFavorite => Some(hang.favorites_end() + PANEL_GAP),
        _ => None,
    }
}

/// The panel that belongs in the sidebar, if one is open: it is not over the page, so the sidebar
/// draws it itself, `left` and `right` from its edges.
pub(super) fn popup_in_rail(
    browser: &BrowserWindow,
    hang: Hang,
    (left, right): (f32, f32),
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Option<Div> {
    browser.popup.filter(|popup| popup.in_rail()).map(|popup| {
        let panel = div().absolute().left(px(left)).right(px(right));
        let panel = match panel_top(popup, hang) {
            Some(top) => panel.top(px(top)),
            None => panel.bottom(px(FOOT_ROOM)),
        };
        panel.child(popup::panel(browser, popup, palette, None, cx))
    })
}
