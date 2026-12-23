//! How Sid's own interface moves, and whether it should: with the system's Reduce motion or
//! Sid's own setting on, panels and tabs take their place without sliding.

use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};

static REDUCED: AtomicBool = AtomicBool::new(false);

/// Whether Sid's interface should move as little as it can.
pub(crate) fn reduced() -> bool {
    REDUCED.load(Ordering::Relaxed)
}

/// Reads the system's setting again, with Sid's own `preference`.
pub(crate) fn refresh(preference: bool) {
    let reduce = preference || system_reduces_motion();
    REDUCED.store(reduce, Ordering::Relaxed);
    // The parts of `design_ui` move, or keep still, with the rest of Sid.
    design_ui::set_reduced_motion(reduce);
}

#[cfg(target_os = "macos")]
fn system_reduces_motion() -> bool {
    use cocoa::base::{BOOL, YES, id, nil};
    use objc::{class, msg_send, sel, sel_impl};
    // SAFETY: NSWorkspace is asked on the main thread, where the app reads its settings.
    unsafe {
        let workspace: id = msg_send![class!(NSWorkspace), sharedWorkspace];
        if workspace == nil {
            return false;
        }
        let reduce: BOOL = msg_send![workspace, accessibilityDisplayShouldReduceMotion];
        reduce == YES
    }
}

#[cfg(target_os = "windows")]
fn system_reduces_motion() -> bool {
    platform_windows::preferences::animations().is_ok_and(|on| !on)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn system_reduces_motion() -> bool {
    false
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Reveal {
    change: Option<(Instant, f32)>,
    shown: bool,
}

impl Reveal {
    pub(crate) fn at(shown: bool) -> Self {
        Self {
            change: None,
            shown,
        }
    }

    pub(crate) fn set(&mut self, shown: bool, now: Instant, seconds: f32) {
        if self.shown != shown {
            self.change = Some((now, self.sample(now, seconds).0));
            self.shown = shown;
        }
    }

    pub(crate) fn sample(self, now: Instant, seconds: f32) -> (f32, bool) {
        self.sample_with(now, seconds, reduced())
    }

    /// Where the motion is at `now`, and whether it still moves; with `reduced`, it is
    /// already where it goes.
    fn sample_with(self, now: Instant, seconds: f32, reduced: bool) -> (f32, bool) {
        let target = if self.shown { 1. } else { 0. };
        if reduced {
            return (target, false);
        }
        let Some((start, from)) = self.change else {
            return (target, false);
        };
        let elapsed = now.saturating_duration_since(start).as_secs_f32();
        let duration = seconds * (target - from).abs().max(0.25);
        if elapsed >= duration {
            return (target, false);
        }
        let eased = 1. - (1. - elapsed / duration).powi(3);
        (from + (target - from) * eased, true)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn reduced_motion_jumps_to_the_end() {
        let start = Instant::now();
        let mut reveal = Reveal::at(false);
        reveal.set(true, start, 0.26);
        let midway = start + Duration::from_millis(60);
        let (moving_at, moving) = reveal.sample_with(midway, 0.26, false);
        assert!(moving && moving_at > 0. && moving_at < 1.);
        assert_eq!(reveal.sample_with(midway, 0.26, true), (1., false));
    }
}
