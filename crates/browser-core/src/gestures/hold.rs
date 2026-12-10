//! Holding back a page menu while the button is down, and what to do with it.

use super::*;

/// How long a page menu that comes before anything is heard of the button is held.
const HOLD_UNKNOWN: Duration = Duration::from_millis(350);
/// How long a page menu waits while the button is down, if its release is never heard of.
const HOLD_DOWN: Duration = Duration::from_secs(8);
/// How long after the button was let go a page menu is still its.
const LATE: Duration = Duration::from_millis(500);

/// What to do with a page menu that was held back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Release<T> {
    /// Show it: the button went up without a gesture.
    Show(T),
    /// Let it go: the drag was a gesture.
    Drop,
}

/// The page menu and the right button. Chromium asks for the page menu when the button goes down on
/// a Mac and when it comes up elsewhere, so a gesture cannot be told from a click in time to keep
/// the menu from opening. The menu is held until the page says how the button came up.
///
/// Time is given by the caller, so that the rules are tested with any clock.
#[derive(Debug)]
pub struct MenuHold<T, I> {
    held: Option<(TabId, T, I)>,
    down: Option<(TabId, I)>,
    ended: Option<(TabId, bool, I)>,
}

impl<T, I> Default for MenuHold<T, I> {
    fn default() -> Self {
        Self {
            held: None,
            down: None,
            ended: None,
        }
    }
}

impl<T, I> MenuHold<T, I>
where
    I: Copy + Clock,
{
    /// The right button went down on a page.
    pub fn pressed(&mut self, tab: TabId, now: I) {
        self.down = Some((tab, now));
        self.ended = None;
    }

    /// The button came up; `gesture` says whether the drag was one.
    pub fn released(&mut self, tab: TabId, gesture: bool, now: I) -> Option<Release<T>> {
        self.down = None;
        self.ended = Some((tab, gesture, now));
        let (held_tab, menu, since) = self.held.take()?;
        if held_tab != tab {
            // Another page's menu is not this release's to settle.
            self.held = Some((held_tab, menu, since));
            return None;
        }
        Some(if gesture {
            Release::Drop
        } else {
            Release::Show(menu)
        })
    }

    /// A page asked for its menu. Shown now, dropped, or held (nothing returned).
    pub fn menu(&mut self, tab: TabId, menu: T, now: I) -> Option<Release<T>> {
        if let Some((ended_tab, gesture, at)) = self.ended
            && ended_tab == tab
            && now.since(at) <= LATE
        {
            return Some(if gesture {
                Release::Drop
            } else {
                Release::Show(menu)
            });
        }
        self.held = Some((tab, menu, now));
        None
    }

    /// Lets a menu go that waited for a word that did not come: a page that tells nothing of its
    /// button (an internal page, or one the bridge does not reach) gets its menu a moment late.
    pub fn tick(&mut self, now: I) -> Option<Release<T>> {
        let (tab, since) = self.held.as_ref().map(|(tab, _, at)| (*tab, *at))?;
        let waited = now.since(since);
        let limit = match self.down {
            Some((down_tab, _)) if down_tab == tab => HOLD_DOWN,
            _ => HOLD_UNKNOWN,
        };
        if waited < limit {
            return None;
        }
        let (_, menu, _) = self.held.take()?;
        self.down = None;
        Some(Release::Show(menu))
    }

    /// A tab went: what is held for it goes with it.
    pub fn forget(&mut self, tab: TabId) {
        if self.held.as_ref().is_some_and(|(held, _, _)| *held == tab) {
            self.held = None;
        }
        if self.down.is_some_and(|(down, _)| down == tab) {
            self.down = None;
        }
    }

    pub fn is_holding(&self) -> bool {
        self.held.is_some()
    }
}

/// A moment, as the hold counts time.
pub trait Clock {
    /// How long since `earlier`.
    fn since(self, earlier: Self) -> Duration;
}

impl Clock for std::time::Instant {
    fn since(self, earlier: Self) -> Duration {
        self.saturating_duration_since(earlier)
    }
}
