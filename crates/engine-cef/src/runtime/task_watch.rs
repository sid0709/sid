//! Chromium's task manager, kept observed between reads.
//!
//! The task manager measures a task only while something observes it, and `task_manager_get`
//! makes a new observer each time it is called. The first reading of a task's memory comes back a
//! moment after the observer is made, and every measurement goes when the last observer does. A
//! handle made for one read and let go after it therefore never reads a number: the memory of every
//! task is 0, and so is its processor use. So one handle is kept here, made when a read first asks
//! for it and let go after `KEEP` without a read, so that Chromium does not measure its processes
//! for nobody. It belongs to the thread that owns the browser, the only one that may read the
//! task manager.

use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use cef::{TaskManager, task_manager_get};

use super::task_notes;

/// How long the handle is kept after the last read: long enough for the cards of tabs that are
/// hovered one after the other to find a number ready, and for the task manager's page to be
/// read once a second.
const KEEP: Duration = Duration::from_secs(30);

struct Kept {
    manager: TaskManager,
    read: Instant,
}

thread_local! {
    static KEPT: RefCell<Option<Kept>> = const { RefCell::new(None) };
}

/// Runs `with` on the task manager, which is observed from now on if nothing observed it, and
/// stays observed for `KEEP` after this. None when Chromium gives no task manager: off the
/// browser's thread, or while it is not running.
pub(super) fn read<T>(with: impl FnOnce(&TaskManager) -> T) -> Option<T> {
    task_notes::asked();
    KEPT.with_borrow_mut(|kept| {
        let now = Instant::now();
        if kept.is_none() {
            *kept = task_manager_get().map(|manager| Kept { manager, read: now });
            if kept.is_none() {
                task_notes::no_manager();
            }
        }
        let kept = kept.as_mut()?;
        kept.read = now;
        Some(with(&kept.manager))
    })
}

/// Lets the handle go when nothing has read it for `KEEP`. Called as the engine's work runs.
pub(super) fn release_idle(now: Instant) {
    KEPT.with_borrow_mut(|kept| {
        if kept.as_ref().is_some_and(|kept| idle(kept.read, now)) {
            *kept = None;
        }
    });
}

/// Lets the handle go now: before `CefShutdown`, which frees what letting go reaches, rather than
/// when the thread ends.
pub(super) fn release() {
    KEPT.with_borrow_mut(|kept| *kept = None);
}

/// Whether a handle last read at `read` has gone unread for `KEEP` by `now`.
fn idle(read: Instant, now: Instant) -> bool {
    now.saturating_duration_since(read) >= KEEP
}

/// A task's memory in bytes once Chromium has measured it. CEF tells 0 (its header says -1) for a
/// task whose first reading is not back yet, and a task that runs takes some memory: neither 0 nor
/// less is a measurement.
pub(super) fn measured(bytes: i64) -> Option<u64> {
    u64::try_from(bytes).ok().filter(|bytes| *bytes > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_handle_is_kept_for_thirty_seconds_after_its_last_read() {
        let read = Instant::now();
        assert!(!idle(read, read));
        assert!(!idle(read, read + KEEP - Duration::from_millis(1)));
        assert!(idle(read, read + KEEP));
        assert!(idle(read, read + KEEP * 2));
    }

    #[test]
    fn a_clock_that_runs_backwards_does_not_let_the_handle_go() {
        let read = Instant::now() + Duration::from_secs(5);
        assert!(!idle(read, read - Duration::from_secs(5)));
    }

    #[test]
    fn memory_is_a_measurement_only_when_it_is_more_than_nothing() {
        assert_eq!(measured(0), None);
        assert_eq!(measured(-1), None);
        assert_eq!(measured(1), Some(1));
        assert_eq!(measured(150 * 1_048_576), Some(157_286_400));
    }
}
