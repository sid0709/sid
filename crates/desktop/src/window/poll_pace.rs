//! How often a window ticks (`BrowserWindow::poll`). Each tick places the pages over the window's
//! layout and takes what the engine reported, so it runs every 10 ms while anything happens: the
//! engine reported something, an agent works, the pointer moved or the window changed size. Once
//! the window has been quiet for `SETTLE`, it ticks at 30 a second while it is in front and 10 a
//! second behind, as a window that shows nothing new needs no more; the next event brings it back.

use std::time::{Duration, Instant};

use gpui::{Bounds, Pixels, Point};

/// A tick while anything happens.
pub(super) const BUSY: Duration = Duration::from_millis(10);
/// A tick of a quiet window in front.
const QUIET_FRONT: Duration = Duration::from_millis(33);
/// A tick of a quiet window behind others.
const QUIET_BEHIND: Duration = Duration::from_millis(100);
/// How long a window stays quick after the last thing that happened.
const SETTLE: Duration = Duration::from_secs(1);

/// What the window looked like at a tick.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Look {
    pub(super) front: bool,
    pub(super) pointer: Point<Pixels>,
    pub(super) bounds: Bounds<Pixels>,
}

/// The pace of one window's ticks.
pub(super) struct Pace {
    last: Option<Look>,
    lively_until: Instant,
}

impl Pace {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            last: None,
            lively_until: now + SETTLE,
        }
    }

    /// The wait before the next tick, after a tick that was `busy` and saw `look`.
    pub(super) fn after_tick(&mut self, busy: bool, look: Look, now: Instant) -> Duration {
        let moved = self
            .last
            .is_some_and(|last| last.pointer != look.pointer || last.bounds != look.bounds);
        if busy || moved || self.last.is_some_and(|last| last.front != look.front) {
            self.lively_until = now + SETTLE;
        }
        self.last = Some(look);
        if now < self.lively_until {
            BUSY
        } else if look.front {
            QUIET_FRONT
        } else {
            QUIET_BEHIND
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, px, size};

    use super::*;

    fn look(front: bool, x: f32) -> Look {
        Look {
            front,
            pointer: point(px(x), px(0.)),
            bounds: Bounds::new(point(px(0.), px(0.)), size(px(800.), px(600.))),
        }
    }

    #[test]
    fn a_window_ticks_fast_while_things_happen_and_slows_when_quiet() {
        let start = Instant::now();
        let mut pace = Pace::new(start);
        assert_eq!(pace.after_tick(false, look(true, 1.), start), BUSY);
        let later = start + SETTLE + Duration::from_millis(1);
        assert_eq!(pace.after_tick(false, look(true, 1.), later), QUIET_FRONT);
        // The pointer moves: quick again for a while.
        assert_eq!(pace.after_tick(false, look(true, 5.), later), BUSY);
        let quiet = later + SETTLE + Duration::from_millis(1);
        assert_eq!(pace.after_tick(false, look(true, 5.), quiet), QUIET_FRONT);
        // The engine reports something.
        assert_eq!(pace.after_tick(true, look(true, 5.), quiet), BUSY);
    }

    #[test]
    fn a_quiet_window_behind_others_ticks_slowest() {
        let start = Instant::now();
        let mut pace = Pace::new(start);
        pace.after_tick(false, look(false, 1.), start);
        let later = start + SETTLE + Duration::from_millis(1);
        assert_eq!(pace.after_tick(false, look(false, 1.), later), QUIET_BEHIND);
        // Brought to the front: quick at once.
        assert_eq!(pace.after_tick(false, look(true, 1.), later), BUSY);
    }
}
