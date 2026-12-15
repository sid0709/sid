//! A pinch on the trackpad, told from its magnify events: fingers closing far enough open the tab
//! overview, as in Safari, and fingers opening leave it. One gesture does one thing at most.

use std::time::{Duration, Instant};

/// How far the fingers close in one gesture (the sum of its magnifications) to open the overview.
const CLOSED: f64 = -0.2;
/// How far they open to leave it.
const OPENED: f64 = 0.2;
/// How long after a page was last pinch-zoomed a pinch is still the page's: closing the fingers on
/// a zoomed page zooms it out, and the same gesture going on is not a wish for the overview.
const ZOOM_GRACE: Duration = Duration::from_millis(400);

/// Where a magnify event is in its gesture (`NSEventPhase`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Began,
    Changed,
    Ended,
}

/// What a pinch asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Gesture {
    /// The fingers closed: the overview, unless the page was zoomed since `began`.
    In { began: Instant },
    /// The fingers opened: back from the overview.
    Out,
}

/// One gesture of the fingers, as its events come.
#[derive(Default)]
pub(super) struct Pinch {
    began: Option<Instant>,
    total: f64,
    done: bool,
}

impl Pinch {
    pub(super) fn event(
        &mut self,
        phase: Phase,
        magnification: f64,
        now: Instant,
    ) -> Option<Gesture> {
        match phase {
            Phase::Began => {
                *self = Self {
                    began: Some(now),
                    total: 0.,
                    done: false,
                };
            }
            Phase::Ended => {
                *self = Self::default();
                return None;
            }
            Phase::Changed => {}
        }
        let began = self.began?;
        if self.done || !magnification.is_finite() {
            return None;
        }
        self.total += magnification;
        if self.total <= CLOSED {
            self.done = true;
            return Some(Gesture::In { began });
        }
        if self.total >= OPENED {
            self.done = true;
            return Some(Gesture::Out);
        }
        None
    }
}

/// Whether a pinch that began at `began` belongs to the page: it was zoomed in when it began, or
/// its zoom changed after (it was zoomed out by this very pinch). `zoom` is the page's last report:
/// zoomed or not, and when.
pub(super) fn page_takes(zoom: Option<(bool, Instant)>, began: Instant) -> bool {
    zoom.is_some_and(|(zoomed, at)| zoomed || at + ZOOM_GRACE >= began)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(pinch: &mut Pinch, start: Instant, amounts: &[f64]) -> Vec<Gesture> {
        let mut fired = Vec::new();
        fired.extend(pinch.event(Phase::Began, 0., start));
        for (index, amount) in amounts.iter().enumerate() {
            let at = start + Duration::from_millis(16 * (index as u64 + 1));
            fired.extend(pinch.event(Phase::Changed, *amount, at));
        }
        fired.extend(pinch.event(Phase::Ended, 0., start + Duration::from_secs(1)));
        fired
    }

    #[test]
    fn closing_the_fingers_far_enough_asks_for_the_overview_once() {
        let start = Instant::now();
        let mut pinch = Pinch::default();
        let fired = steps(&mut pinch, start, &[-0.05, -0.08, -0.09, -0.1, -0.2]);
        assert_eq!(fired, vec![Gesture::In { began: start }]);
    }

    #[test]
    fn a_small_pinch_or_one_that_comes_back_asks_for_nothing() {
        let start = Instant::now();
        let mut pinch = Pinch::default();
        assert!(steps(&mut pinch, start, &[-0.05, -0.05]).is_empty());
        assert!(steps(&mut pinch, start, &[-0.15, 0.1, -0.1]).is_empty());
    }

    #[test]
    fn opening_the_fingers_asks_to_leave() {
        let start = Instant::now();
        let mut pinch = Pinch::default();
        assert_eq!(steps(&mut pinch, start, &[0.1, 0.15]), vec![Gesture::Out]);
    }

    #[test]
    fn events_without_a_beginning_are_not_a_gesture() {
        let start = Instant::now();
        let mut pinch = Pinch::default();
        assert_eq!(pinch.event(Phase::Changed, -1., start), None);
        assert_eq!(pinch.event(Phase::Changed, f64::NAN, start), None);
    }

    #[test]
    fn a_pinch_on_a_zoomed_page_is_the_page_s() {
        let start = Instant::now();
        // Never zoomed, or zoomed out long before: the overview.
        assert!(!page_takes(None, start));
        assert!(!page_takes(
            Some((false, start - Duration::from_secs(5))),
            start
        ));
        // Zoomed in when the pinch began, or zoomed out by it.
        assert!(page_takes(
            Some((true, start - Duration::from_secs(5))),
            start
        ));
        assert!(page_takes(
            Some((false, start + Duration::from_millis(100))),
            start
        ));
    }
}
