//! When Sid brings back a window that AppKit shows and that is in no Space
//! (`host/macos/lost_windows.rs` does it): once it has been so for a moment, as a window between
//! Spaces is only for a moment, and while no native menu is open, as one was when the window server
//! took Sid's windows out of their Space on 2026-12-20. Two tries, the second another way, which
//! waits for Sid in front; a few tries a minute at most, so that a window macOS keeps taking out is
//! not brought back without end; and every time the person asks, with a click on Sid in the Dock.

use std::{
    cell::RefCell,
    collections::HashMap,
    sync::atomic::Ordering,
    time::{Duration, Instant},
};

use super::{MENUS_OPEN, observe};
use crate::{
    diagnostics::line,
    host::macos::lost_windows::{self, Way},
};

/// How long a window is in no Space before it is brought back.
const WAIT: Duration = Duration::from_millis(400);
/// How many tries a window gets, the second another way (`Way::of_try`), with Sid in front.
const TRIES: u32 = 2;
/// How long after a try the window is looked at again, and tried again when it is still lost.
const AFTER_TRY: Duration = Duration::from_millis(600);
/// The most tries in a minute, all windows together, but for those the person asks for.
const PER_MINUTE: usize = 4;
const MINUTE: Duration = Duration::from_secs(60);

/// The tries at one window in no Space.
#[derive(Default)]
struct Tries {
    count: u32,
    last: Option<Instant>,
    /// That Sid could not bring it back has been said.
    said: bool,
}

#[derive(Default)]
struct Rescue {
    tries: HashMap<isize, Tries>,
    /// When the tries of the last minute were.
    recent: Vec<Instant>,
}

impl Rescue {
    /// The windows to try now, each with the count of this try: `lost` holds each window in no
    /// Space with when it was first found so. `asked`: the person asked for Sid's windows; `front`:
    /// Sid is the app in front, which the second way needs.
    fn due(
        &mut self,
        lost: &[(isize, Instant)],
        now: Instant,
        asked: bool,
        front: bool,
    ) -> Vec<(isize, u32)> {
        self.recent
            .retain(|at| now.saturating_duration_since(*at) < MINUTE);
        let mut due = Vec::new();
        for (number, since) in lost {
            let tries = self.tries.entry(*number).or_default();
            if asked {
                *tries = Tries::default();
            }
            let waited = asked || now.saturating_duration_since(*since) >= WAIT;
            let rested = tries
                .last
                .is_none_or(|at| now.saturating_duration_since(at) >= AFTER_TRY);
            let room = asked || self.recent.len() < PER_MINUTE;
            if !waited || !rested || tries.count >= TRIES || !room {
                continue;
            }
            if Way::of_try(tries.count + 1).needs_front() && !front {
                continue;
            }
            tries.count += 1;
            tries.last = Some(now);
            self.recent.push(now);
            due.push((*number, tries.count));
        }
        due
    }

    /// The windows still in no Space a while after their last try: each said once.
    fn given_up(&mut self, lost: &[(isize, Instant)], now: Instant) -> Vec<isize> {
        lost.iter()
            .filter_map(|(number, _)| {
                let tries = self.tries.get_mut(number)?;
                let done = tries.count >= TRIES
                    && !tries.said
                    && tries
                        .last
                        .is_some_and(|at| now.saturating_duration_since(at) >= AFTER_TRY);
                tries.said |= done;
                done.then_some(*number)
            })
            .collect()
    }

    /// The window is in no Space no longer: how many tries it had.
    fn forget(&mut self, number: isize) -> u32 {
        self.tries.remove(&number).map_or(0, |tries| tries.count)
    }
}

thread_local! { static RESCUE: RefCell<Rescue> = RefCell::default(); }

/// Brings back the windows of `lost` that are due, and says which Sid could not bring back. On
/// the main thread, after each look at the windows.
pub(super) fn run(lost: &[(isize, Instant)], asked: bool) {
    if lost.is_empty() || MENUS_OPEN.load(Ordering::Relaxed) > 0 {
        return;
    }
    let now = Instant::now();
    let front = lost_windows::in_front();
    let due = RESCUE.with_borrow_mut(|rescue| rescue.due(lost, now, asked, front));
    for (number, count) in due {
        let way = Way::of_try(count);
        if lost_windows::bring_back(number, way) {
            line(
                "window",
                &format!(
                    "window {number:#x} is in no Space: Sid brings it back by {} (try {count} of {TRIES})",
                    way.says()
                ),
            );
            observe::look_again(AFTER_TRY + Duration::from_millis(50));
        }
    }
    for number in RESCUE.with_borrow_mut(|rescue| rescue.given_up(lost, now)) {
        line(
            "window",
            &format!(
                "window {number:#x} is still in no Space after {TRIES} tries: Sid tries again when \
                 its icon in the Dock is clicked"
            ),
        );
    }
}

/// The window is in a Space again, or gone: how many times Sid tried to bring it back.
pub(super) fn forget(number: isize) -> u32 {
    RESCUE.with_borrow_mut(|rescue| rescue.forget(number))
}

/// How soon after a window is first found in no Space it is looked at again, to bring it back.
pub(super) fn first_look() -> Duration {
    WAIT + Duration::from_millis(50)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{AFTER_TRY, PER_MINUTE, Rescue, TRIES, WAIT};

    fn ms(count: u64) -> Duration {
        Duration::from_millis(count)
    }

    #[test]
    fn a_window_is_brought_back_after_a_moment_twice_at_most() {
        let start = Instant::now();
        let lost = [(0x2d6e, start)];
        let mut rescue = Rescue::default();
        assert!(
            rescue.due(&lost, start + ms(100), false, true).is_empty(),
            "a window between Spaces for a moment is left alone"
        );
        assert_eq!(
            rescue.due(&lost, start + WAIT, false, true),
            vec![(0x2d6e, 1)]
        );
        assert!(
            rescue
                .due(&lost, start + WAIT + ms(100), false, true)
                .is_empty(),
            "the next try waits for the first to take"
        );
        let second = start + WAIT + AFTER_TRY;
        assert_eq!(rescue.due(&lost, second, false, true), vec![(0x2d6e, 2)]);
        assert!(
            rescue
                .due(&lost, second + AFTER_TRY, false, true)
                .is_empty()
        );
        assert_eq!(TRIES, 2);
    }

    #[test]
    fn a_window_still_lost_after_its_tries_is_said_once() {
        let start = Instant::now();
        let lost = [(0x2d6e, start)];
        let mut rescue = Rescue::default();
        rescue.due(&lost, start + WAIT, false, true);
        let second = start + WAIT + AFTER_TRY;
        rescue.due(&lost, second, false, true);
        assert!(rescue.given_up(&lost, second + ms(100)).is_empty());
        assert_eq!(rescue.given_up(&lost, second + AFTER_TRY), vec![0x2d6e]);
        assert!(rescue.given_up(&lost, second + AFTER_TRY * 2).is_empty());
        assert_eq!(rescue.forget(0x2d6e), 2);
        assert_eq!(rescue.forget(0x2d6e), 0);
    }

    #[test]
    fn the_person_asking_tries_again_at_once_whatever_was_tried() {
        let start = Instant::now();
        let lost = [(0x2d6e, start)];
        let mut rescue = Rescue::default();
        rescue.due(&lost, start + WAIT, false, true);
        rescue.due(&lost, start + WAIT + AFTER_TRY, false, true);
        let later = start + WAIT + AFTER_TRY * 3;
        assert!(rescue.due(&lost, later, false, true).is_empty());
        assert_eq!(rescue.due(&lost, later, true, true), vec![(0x2d6e, 1)]);
        let found_now = [(0x2d6f, later)];
        assert_eq!(
            rescue.due(&found_now, later, true, true),
            vec![(0x2d6f, 1)],
            "asked, a window just found is not waited for"
        );
    }

    #[test]
    fn a_few_tries_a_minute_at_most() {
        let start = Instant::now();
        let mut rescue = Rescue::default();
        let mut tried = 0;
        for window in 0..10 {
            let lost = [(window, start)];
            tried += rescue.due(&lost, start + WAIT, false, true).len();
        }
        assert_eq!(tried, PER_MINUTE);
        let lost = [(99, start)];
        assert_eq!(
            rescue
                .due(&lost, start + Duration::from_secs(61), false, true)
                .len(),
            1,
            "a minute on, there is room again"
        );
    }

    #[test]
    fn the_second_try_waits_for_sid_in_front() {
        let start = Instant::now();
        let lost = [(0x360f, start)];
        let mut rescue = Rescue::default();
        assert_eq!(
            rescue.due(&lost, start + WAIT, false, false),
            vec![(0x360f, 1)]
        );
        let later = start + WAIT + AFTER_TRY;
        assert!(
            rescue.due(&lost, later, false, false).is_empty(),
            "behind another app"
        );
        assert!(
            rescue.given_up(&lost, later + AFTER_TRY).is_empty(),
            "not given up while it waits"
        );
        assert_eq!(
            rescue.due(&lost, later + AFTER_TRY, false, true),
            vec![(0x360f, 2)]
        );
    }
}
