//! The panels the sidebar draws itself (`Popup::in_rail`), and where each hangs: from what opens
//! it, under it, or above the foot when it opens from there.

use design_tokens::rail;

use super::*;

/// Where the parts of the sidebar are, for the panels that hang from them.
#[derive(Clone, Copy)]
pub(super) struct Hang {
    /// How far down the favorites start.
    pub(super) favorites_start: f32,
    /// How many lines of favorites there are, the one with the tile that pins another included.
    pub(super) favorite_lines: usize,
    /// Whether the panel was opened from the foot of the sidebar and not from its top. The spaces
    /// are opened from both, and hang from the one that did.
    pub(super) from_foot: bool,
}

impl Hang {
    /// `height` is the window's, which the pointer's place when the panel opened is told against.
    pub(super) fn of(browser: &BrowserWindow, favorites_start: f32, height: f32) -> Self {
        let pinned = browser.tabs.visible().filter(|tab| tab.pinned).count();
        Self {
            favorites_start,
            favorite_lines: (pinned + 1).div_ceil(4),
            from_foot: opened_from_foot(browser.popup_anchor, height),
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

/// Whether the pointer was at the foot of the sidebar when a panel opened: in the lower half of the
/// window, `height` tall, where the foot is, and not in the upper half, where the row with the
/// space's name is. A panel that was opened with no pointer to tell hangs from the top.
pub(super) fn opened_from_foot(anchor: Option<gpui::Point<gpui::Pixels>>, height: f32) -> bool {
    anchor.is_some_and(|point| point.y.to_f64() as f32 > height / 2.)
}

/// How far down a panel starts, when it hangs from something at the top of the sidebar: the spaces
/// and the choice of an icon for one from the row with the space's name, and the panel that pins a
/// favorite from the favorites, each right under what has the button that opens it. The others
/// open from the foot, and sit above it, as do the spaces and their icons when the foot opened
/// them: a press on a space there, or on the tile that stands for the spaces in a collapsed
/// sidebar.
pub(super) fn panel_top(popup: Popup, hang: Hang) -> Option<f32> {
    match popup {
        Popup::Workspaces | Popup::WorkspaceIcon(_) if !hang.from_foot => {
            Some(hang.space_end() + PANEL_GAP)
        }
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
        // A panel over the sidebar is pressed for itself, and moves no window.
        let panel = div()
            .absolute()
            .left(px(left))
            .right(px(right))
            .keeps_press();
        let panel = match panel_top(popup, hang) {
            Some(top) => panel.top(px(top)),
            None => panel.bottom(px(FOOT_ROOM)),
        };
        panel.child(popup::look::lifted(
            popup,
            palette,
            None,
            [popup::panel(browser, popup, palette, None, cx).into_any_element()],
        ))
    })
}
