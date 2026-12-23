//! The collapsed sidebar opening over the page while the pointer is on it.
//!
//! The wide sidebar that opens is a flyout: it covers the page and does not move it. It opens
//! after the pointer has rested on the collapsed sidebar for a moment, and closes a little after
//! the pointer is off it, so that a pointer that only passes by, or strays over the edge, does
//! not make it flicker. It widens out of the collapsed sidebar as it opens and narrows back into
//! it as it closes, over a moment, and an opening that is turned round half way goes back from
//! where it is.
//!
//! Where the pointer is comes from the system, a few times a second, and not from the window's
//! hover events. A page has a view of its own, and while the page has the keyboard that view is
//! sent the mouse's moves: the window hears of none of them, so it could never learn that the
//! pointer had come to the sidebar, or that it had gone off it onto the page. The hovers stand in
//! only where the platform does not say where the pointer is.

use std::time::{Duration, Instant};

use gpui::{Context, Pixels, Point, Task, Timer, Window};

use super::{BrowserWindow, screen};
use crate::{
    chrome::{COLLAPSED_WIDTH, GUTTER, RailMode, TABS_WIDTH, motion::Reveal, popup::Popup},
    toolbar,
};

/// How long the pointer rests on the collapsed sidebar before it opens.
const OPEN_AFTER: Duration = Duration::from_millis(140);
/// How long the pointer is off the opened sidebar before it closes.
const CLOSE_AFTER: Duration = Duration::from_millis(260);
/// How often the pointer is looked for while the sidebar is collapsed, and how often while the
/// window is not the one in use, which needs no quick answer.
const LOOK_EVERY: Duration = Duration::from_millis(50);
const LOOK_IDLE: Duration = Duration::from_millis(300);
/// How long the flyout takes to open or close, in seconds, a little under the canvas's calm
/// motion: it is the answer to a pointer that is waiting for it.
const MOVE_SECONDS: f32 = 0.22;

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
    /// How far open the flyout is drawn. It follows `open` over a moment, so it is still drawn, and
    /// closing, a little after `open` is false.
    reveal: Reveal,
    timer: Option<Task<()>>,
    /// The loop that looks where the pointer is, for as long as the sidebar is collapsed.
    look: Option<Task<()>>,
    /// The last look found where the pointer is. The sidebar goes by that then, and the window's
    /// hovers, which a page that has the keyboard takes away, are not heeded.
    sees_pointer: bool,
}

impl RailPeek {
    /// Opens or shuts the flyout: it widens or narrows from where it is now.
    fn set_open(&mut self, open: bool, now: Instant) {
        self.open = open;
        self.reveal.set(open, now, MOVE_SECONDS);
    }

    /// How far open the flyout is as it is drawn, from 0 (not drawn) to 1, and whether it is still
    /// moving. A person who has asked for less motion has it open or shut at once.
    pub(crate) fn reveal(&self) -> (f32, bool) {
        self.reveal_at(Instant::now())
    }

    fn reveal_at(&self, now: Instant) -> (f32, bool) {
        self.reveal.sample(now, MOVE_SECONDS)
    }

    /// Whether the pointer's place asks for the sidebar to be open.
    fn wanted(&self) -> bool {
        (self.on_rail || self.on_flyout) && !self.dismissed
    }

    /// Whether the window is being moved by the collapsed sidebar, which a pointer resting on the
    /// sidebar would otherwise open while it carries the window. The sidebar then stays shut until
    /// the pointer has left it, as after Escape.
    fn carried(&mut self) -> bool {
        let carried = !self.open && super::drag::moving();
        self.dismissed |= carried;
        carried
    }

    /// What to move to, and after how long, when the pointer's place and the sidebar disagree.
    fn pending(&self) -> Option<(bool, Duration)> {
        let wanted = self.wanted();
        (wanted != self.open).then_some((wanted, if wanted { OPEN_AFTER } else { CLOSE_AFTER }))
    }

    /// Notes where the pointer is. Off both parts of the sidebar ends a dismissal. Whether that
    /// changed anything is the answer, so that a place noted again and again moves nothing.
    fn point(&mut self, on_rail: Option<bool>, on_flyout: Option<bool>) -> bool {
        let before = (self.on_rail, self.on_flyout, self.dismissed);
        if let Some(on_rail) = on_rail {
            self.on_rail = on_rail;
        }
        if let Some(on_flyout) = on_flyout {
            self.on_flyout = on_flyout;
        }
        if !self.on_rail && !self.on_flyout {
            self.dismissed = false;
        }
        before != (self.on_rail, self.on_flyout, self.dismissed)
    }

    /// Back to closed with nothing pending: the sidebar is no longer collapsed, or something
    /// else has the page's one cut-out. The loop that looks for the pointer goes on.
    fn reset(&mut self) {
        let (look, sees_pointer) = (self.look.take(), self.sees_pointer);
        *self = Self::default();
        self.look = look;
        self.sees_pointer = sees_pointer;
    }
}

/// Where the pointer is, as the window's own coordinates give it: whether it is on the collapsed
/// sidebar, and whether it is on the opened one, which only counts while that is open. Both
/// start under the toolbar, which runs the width of the window above them.
fn places(pointer: Point<Pixels>, window_height: Pixels, open: bool) -> (bool, bool) {
    let (x, y) = (f32::from(pointer.x), f32::from(pointer.y));
    let (top, bottom) = (toolbar::HEIGHT, f32::from(window_height));
    let on_rail = (0. ..COLLAPSED_WIDTH).contains(&x) && (top..bottom).contains(&y);
    let on_flyout = open && (0. ..=TABS_WIDTH).contains(&x) && (top..=bottom - GUTTER).contains(&y);
    (on_rail, on_flyout)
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
        if self.peek.sees_pointer || !self.profile.auto_expand_tabs {
            return;
        }
        self.peek.point(Some(hovered), None);
        self.sync_peek(window, cx);
    }

    pub(crate) fn hover_flyout(
        &mut self,
        hovered: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.peek.sees_pointer || !self.profile.auto_expand_tabs {
            return;
        }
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
                if open && browser.peek.carried() {
                    return;
                }
                if browser.peek.wanted() == open && browser.peek.open != open {
                    browser.peek.set_open(open, Instant::now());
                    cx.notify();
                }
            });
        }));
    }

    /// Looks where the pointer is, and moves the sidebar if that asks for it. The answer is how
    /// long to wait before looking again, or None where the platform does not say where the
    /// pointer is, and there is nothing to look for.
    fn look_for_pointer(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Duration> {
        let Some(pointer) = screen::pointer_in_window(window) else {
            self.peek.sees_pointer = false;
            return None;
        };
        self.peek.sees_pointer = true;
        // A sidebar that opens only from its button has nothing to open here, and a panel from
        // elsewhere has the page's cut-out, so the flyout stays shut.
        let held =
            !self.profile.auto_expand_tabs || self.popup.is_some_and(|popup| !popup.in_rail());
        let (on_rail, on_flyout) = if held {
            (false, false)
        } else {
            // Windows: the chrome begins under what of the window lies above the screen.
            #[cfg(target_os = "windows")]
            {
                let edge = gpui::px(self.top_edge);
                let pointer = gpui::point(pointer.x, pointer.y - edge);
                places(pointer, window.viewport_size().height - edge, self.peek.open)
            }
            #[cfg(not(target_os = "windows"))]
            places(pointer, window.viewport_size().height, self.peek.open)
        };
        // A name typed in the flyout keeps it open, wherever the pointer goes.
        let on_flyout = on_flyout || (self.workspace_edit.is_some() && self.peek.open);
        self.peek.carried();
        if self.peek.point(Some(on_rail), Some(on_flyout)) {
            self.sync_peek(window, cx);
        }
        Some(if window.is_window_active() {
            LOOK_EVERY
        } else {
            LOOK_IDLE
        })
    }

    /// Closes the flyout, for Escape. It stays closed until the pointer has left the sidebar.
    pub(crate) fn dismiss_peek(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.peek.open {
            return false;
        }
        self.peek.timer = None;
        self.peek.set_open(false, Instant::now());
        self.peek.dismissed = true;
        cx.notify();
        true
    }

    /// Lets the collapsed sidebar open on its own while the pointer rests on it, or stops that:
    /// it then opens only from its own button.
    pub(crate) fn toggle_auto_expand(&mut self, cx: &mut Context<Self>) {
        self.profile.auto_expand_tabs = !self.profile.auto_expand_tabs;
        self.peek.reset();
        self.save_profile();
        cx.notify();
    }

    /// Keeps what the flyout knows in step with the window, as it is drawn, and keeps the look
    /// for the pointer going for as long as the sidebar is collapsed.
    pub(super) fn settle_peek(
        &mut self,
        mode: RailMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let outside = self.popup.is_some_and(|popup| !popup.in_rail());
        if mode != RailMode::Collapsed || outside {
            self.peek.reset();
        }
        if mode != RailMode::Collapsed {
            self.peek.look = None;
            self.peek.sees_pointer = false;
        } else if self.peek.look.is_none() {
            self.peek.look = Some(cx.spawn_in(window, async move |view, cx| {
                let mut wait = LOOK_EVERY;
                loop {
                    Timer::after(wait).await;
                    let looked = view.update_in(cx, |browser, window, cx| {
                        browser.look_for_pointer(window, cx)
                    });
                    match looked {
                        Ok(Some(next)) => wait = next,
                        // The window is gone, or the platform does not say where the pointer is.
                        Ok(None) | Err(_) => break,
                    }
                }
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, px};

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
    fn the_flyout_widens_over_a_moment_and_turns_round_where_it_is() {
        let mut peek = RailPeek::default();
        let start = Instant::now();
        assert_eq!(peek.reveal_at(start), (0., false), "shut and still");
        peek.set_open(true, start);
        let at = |ms: u64| start + Duration::from_millis(ms);
        let (early, moving) = peek.reveal_at(at(40));
        assert!(moving && early > 0. && early < 1., "opening: {early}");
        let (later, _) = peek.reveal_at(at(120));
        assert!(later > early, "it keeps widening: {early} then {later}");
        assert_eq!(peek.reveal_at(at(1000)), (1., false), "open and still");
        // Closing narrows it, and is still drawn a moment after `open` is false.
        peek.set_open(false, at(1000));
        let (closing, moving) = peek.reveal_at(at(1040));
        assert!(!peek.open && moving && closing > 0. && closing < 1.);
        assert_eq!(peek.reveal_at(at(2000)), (0., false));
        // Turned round half way, it goes back from where it was and not from the end.
        peek.set_open(true, at(3000));
        let (half, _) = peek.reveal_at(at(3060));
        peek.set_open(false, at(3060));
        let (turned, moving) = peek.reveal_at(at(3061));
        assert!(
            moving && (turned - half).abs() < 0.05,
            "{half} then {turned}"
        );
    }

    #[test]
    fn a_reset_forgets_everything() {
        let mut peek = RailPeek::default();
        let start = Instant::now();
        let later = start + Duration::from_secs(1);
        peek.point(Some(true), Some(true));
        peek.set_open(true, start);
        peek.dismissed = true;
        assert_eq!(peek.reveal_at(later).0, 1.);
        peek.reset();
        assert!(!peek.open && !peek.dismissed && peek.pending().is_none());
        assert_eq!(
            peek.reveal_at(later).0,
            0.,
            "it is gone at once, not narrowing away"
        );
    }

    #[test]
    fn a_reset_leaves_the_look_for_the_pointer_as_it_was() {
        let mut peek = RailPeek {
            sees_pointer: true,
            ..RailPeek::default()
        };
        peek.point(Some(true), None);
        peek.reset();
        assert!(peek.sees_pointer, "the pointer can still be seen");
        assert!(!peek.on_rail, "but where it was is forgotten");
    }

    #[test]
    fn a_place_noted_again_changes_nothing() {
        let mut peek = RailPeek::default();
        assert!(peek.point(Some(true), Some(false)));
        assert!(
            !peek.point(Some(true), Some(false)),
            "the look at the pointer comes every moment, and must not start the wait over"
        );
        assert!(peek.point(Some(false), Some(false)));
        // Leaving ends a dismissal, and that is a change too.
        peek.dismissed = true;
        assert!(peek.point(None, None));
        assert!(!peek.dismissed);
    }

    #[test]
    fn the_pointer_is_on_the_collapsed_sidebar_under_the_toolbar_and_on_the_opened_one_only_while_open()
     {
        let height = px(800.);
        let at = |x: f32, y: f32, open: bool| places(point(px(x), px(y)), height, open);
        let below = toolbar::HEIGHT + 10.;
        assert_eq!(at(20., below, false), (true, false));
        // The toolbar above it, and the traffic lights in it, are not the sidebar.
        assert_eq!(at(20., toolbar::HEIGHT - 1., false), (false, false));
        // Past its width the pointer is on the page, until the sidebar opens over that.
        assert_eq!(at(COLLAPSED_WIDTH + 20., below, false), (false, false));
        assert_eq!(at(COLLAPSED_WIDTH + 20., below, true), (false, true));
        assert_eq!(at(20., below, true), (true, true), "it covers the rail");
        // The opened sidebar ends where its width does, and above the gutter under it.
        assert_eq!(at(TABS_WIDTH + 2., below, true), (false, false));
        assert_eq!(at(100., 800. - GUTTER + 1., true), (false, false));
        // Off the left of the window is off the sidebar.
        assert_eq!(at(-1., below, true), (false, false));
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
