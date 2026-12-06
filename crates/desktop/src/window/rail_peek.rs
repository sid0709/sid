//! The collapsed sidebar opening over the page while the pointer is on it.
//!
//! The wide sidebar that opens is a flyout: it covers the page and does not move it. It opens
//! after the pointer has rested on the collapsed sidebar for a moment, and closes a little after
//! the pointer is off it, so that a pointer that only passes by, or strays over the edge, does
//! not make it flicker.

use std::time::Duration;

use gpui::{Context, Task, Timer, Window};

use super::BrowserWindow;
use crate::chrome::{RailMode, popup::Popup};

/// How long the pointer rests on the collapsed sidebar before it opens.
const OPEN_AFTER: Duration = Duration::from_millis(140);
/// How long the pointer is off the opened sidebar before it closes.
const CLOSE_AFTER: Duration = Duration::from_millis(260);

#[derive(Default)]
pub(crate) struct RailPeek {
    /// The pointer is on the collapsed sidebar.
    on_rail: bool,
    /// The pointer is on the opened sidebar. It covers the collapsed one, so while it is open
    /// the pointer is on this and not on that.
    on_flyout: bool,
    /// The person closed it with Escape and the pointer has not left since, so it stays closed.
    dismissed: bool,
    open: bool,
    timer: Option<Task<()>>,
}

impl RailPeek {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the pointer's place asks for the sidebar to be open.
    fn wanted(&self) -> bool {
        (self.on_rail || self.on_flyout) && !self.dismissed
    }

    /// What to move to, and after how long, when the pointer's place and the sidebar disagree.
    fn pending(&self) -> Option<(bool, Duration)> {
        let wanted = self.wanted();
        (wanted != self.open).then_some((wanted, if wanted { OPEN_AFTER } else { CLOSE_AFTER }))
    }

    /// Notes where the pointer is. Off both parts of the sidebar ends a dismissal.
    fn point(&mut self, on_rail: Option<bool>, on_flyout: Option<bool>) {
        if let Some(on_rail) = on_rail {
            self.on_rail = on_rail;
        }
        if let Some(on_flyout) = on_flyout {
            self.on_flyout = on_flyout;
        }
        if !self.on_rail && !self.on_flyout {
            self.dismissed = false;
        }
    }

    /// Back to closed with nothing pending: the sidebar is no longer collapsed, or something
    /// else has the page's one cut-out.
    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Whether the flyout is drawn: the collapsed sidebar opened, or a panel that belongs in the
/// sidebar (the bookmarks, the workspaces) open and with nowhere to go but the flyout. A panel
/// from anywhere else takes the cut the page's view has, and the flyout makes way for it.
pub(crate) fn flyout_shown(mode: RailMode, open: bool, popup: Option<Popup>) -> bool {
    mode == RailMode::Collapsed
        && match popup {
            None => open,
            Some(popup) => popup.in_rail(),
        }
}

impl BrowserWindow {
    pub(crate) fn hover_rail(
        &mut self,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.peek.point(Some(hovered), None);
        self.sync_peek(window, cx);
    }

    pub(crate) fn hover_flyout(
        &mut self,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.peek.point(None, Some(hovered));
        self.sync_peek(window, cx);
    }

    fn sync_peek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A pointer that came back, or went, before the wait was over changes nothing.
        self.peek.timer = None;
        let Some((open, wait)) = self.peek.pending() else {
            return;
        };
        self.peek.timer = Some(cx.spawn_in(window, async move |view, cx| {
            Timer::after(wait).await;
            let _ = view.update_in(cx, |browser, _, cx| {
                browser.peek.timer = None;
                if browser.peek.wanted() == open && browser.peek.open != open {
                    browser.peek.open = open;
                    cx.notify();
                }
            });
        }));
    }

    /// Closes the flyout, for Escape. It stays closed until the pointer has left the sidebar.
    pub(crate) fn dismiss_peek(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.peek.open {
            return false;
        }
        self.peek.timer = None;
        self.peek.open = false;
        self.peek.dismissed = true;
        cx.notify();
        true
    }

    /// Keeps what the flyout knows in step with the window, as it is drawn.
    pub(super) fn settle_peek(&mut self, mode: RailMode) {
        let outside = self.popup.is_some_and(|popup| !popup.in_rail());
        if mode != RailMode::Collapsed || outside {
            self.peek.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resting_on_the_collapsed_sidebar_opens_it_after_a_moment() {
        let mut peek = RailPeek::default();
        assert_eq!(peek.pending(), None);
        peek.point(Some(true), None);
        assert_eq!(peek.pending(), Some((true, OPEN_AFTER)));
        peek.open = true;
        assert_eq!(peek.pending(), None);
    }

    #[test]
    fn the_pointer_moving_from_the_rail_onto_the_flyout_keeps_it_open() {
        let mut peek = RailPeek::default();
        peek.point(Some(true), None);
        peek.open = true;
        // The flyout is drawn over the rail: the rail loses the pointer as the flyout gains it,
        // in either order.
        peek.point(Some(false), None);
        assert_eq!(peek.pending(), Some((false, CLOSE_AFTER)));
        peek.point(None, Some(true));
        assert_eq!(peek.pending(), None);
    }

    #[test]
    fn leaving_closes_it_later_than_resting_opened_it() {
        let mut peek = RailPeek::default();
        peek.point(None, Some(true));
        peek.open = true;
        peek.point(None, Some(false));
        let (open, wait) = peek
            .pending()
            .expect("the pointer is gone, so it should close");
        assert!(!open);
        assert!(
            wait > OPEN_AFTER,
            "a stray pointer should not close it at once"
        );
    }

    #[test]
    fn escape_keeps_it_closed_until_the_pointer_has_left() {
        let mut peek = RailPeek::default();
        peek.point(None, Some(true));
        peek.open = true;
        // Escape closes it.
        peek.open = false;
        peek.dismissed = true;
        // The pointer is still on the rail that shows again beneath it.
        peek.point(Some(true), Some(false));
        assert_eq!(peek.pending(), None);
        // Once it has left, resting on the sidebar opens it as before.
        peek.point(Some(false), None);
        assert!(!peek.dismissed);
        peek.point(Some(true), None);
        assert_eq!(peek.pending(), Some((true, OPEN_AFTER)));
    }

    #[test]
    fn a_reset_forgets_everything() {
        let mut peek = RailPeek::default();
        peek.point(Some(true), Some(true));
        peek.open = true;
        peek.dismissed = true;
        peek.reset();
        assert!(!peek.open && !peek.dismissed && peek.pending().is_none());
    }

    #[test]
    fn the_flyout_is_drawn_for_the_collapsed_sidebar_when_opened_or_holding_its_panel() {
        use RailMode::*;
        assert!(flyout_shown(Collapsed, true, None));
        assert!(!flyout_shown(Collapsed, false, None));
        // The workspaces panel has no room in the narrow sidebar: it opens the flyout.
        assert!(flyout_shown(Collapsed, false, Some(Popup::Workspaces)));
        assert!(flyout_shown(Collapsed, true, Some(Popup::History)));
        // A panel from elsewhere takes the page's cut-out, and the flyout is not drawn.
        assert!(!flyout_shown(Collapsed, true, Some(Popup::More)));
        // Only the collapsed sidebar has a flyout.
        assert!(!flyout_shown(Expanded, true, None));
        assert!(!flyout_shown(Hidden, true, Some(Popup::Workspaces)));
    }
}
