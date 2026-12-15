//! Hold ⌘Q to quit, as in Chrome, Firefox, Arc and Dia.
//!
//! The first press of ⌘Q shows "Hold ⌘Q to Quit" in the middle of the screen, and Sid quits only
//! if the keys stay down for a second and a half; letting go before that leaves Sid open while the
//! notice fades. A second press soon after the first quits as well (Chrome's double tap). Once the
//! hold is long enough every window is hidden and Sid waits for Q to come up before it quits, so
//! that the held keys do not go on to quit the app that comes to the front next.
//!
//! The keys are read from the keyboard's own state, as Chrome does (`CGEventSourceKeyState`), so it
//! works whichever window had them, Sid's or a page's. Only ⌘Q pressed on the keyboard is held:
//! Quit Sid chosen in the menu quits at once. The switch is Settings > On startup > Hold ⌘Q to quit
//! (`quit_at_once` off, the default). macOS only; elsewhere the key quits as before.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use gpui::{App, Global};

/// How long ⌘Q is held to quit (Chrome's `kShowDuration`).
const HOLD: Duration = Duration::from_millis(1500);
/// A second press of ⌘Q this soon after the first quits (Chrome's `kTimeDeltaFuzzFactor`).
const AGAIN_WITHIN: Duration = Duration::from_secs(1);
/// How often the keys are read while ⌘Q is held.
#[cfg(target_os = "macos")]
const POLL: Duration = Duration::from_millis(30);
/// The windows come back if Sid is still running this long after it asked to quit.
#[cfg(target_os = "macos")]
const STILL_RUNNING: Duration = Duration::from_secs(3);

/// What a press of ⌘Q starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Press {
    /// The key repeating while it is held: nothing new.
    Repeat,
    /// The first press: the notice shows and the keys are watched.
    Hold,
    /// A second press soon after the first: the windows go at once and Sid quits when Q is up.
    Again,
}

/// What the keys say while ⌘Q is watched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Still held, not yet long enough, or hidden and waiting for Q to come up.
    Holding,
    /// Let go too soon: the notice fades and Sid stays.
    Released,
    /// Held long enough: the windows are hidden, and Sid waits for Q to come up.
    Hide,
    /// Q came up after a hold long enough: quit.
    Quit,
}

/// The state of ⌘Q, kept for the whole app.
#[derive(Default)]
struct QuitKeys {
    /// Since when ⌘Q is held, and whether the windows are hidden already.
    held: Option<(Instant, bool)>,
    /// When the last hold began.
    last: Option<Instant>,
}

impl Global for QuitKeys {}

impl QuitKeys {
    fn press(&mut self, now: Instant) -> Press {
        if self.held.is_some() {
            return Press::Repeat;
        }
        let again = self
            .last
            .is_some_and(|last| now.saturating_duration_since(last) < AGAIN_WITHIN);
        self.last = Some(now);
        self.held = Some((now, again));
        if again { Press::Again } else { Press::Hold }
    }

    /// What to do at `now`, given whether Q and ⌘ are down. Before the windows are hidden both
    /// keys must stay down; after, only Q is waited for, since it is Q that repeats.
    fn step(&mut self, q: bool, command: bool, now: Instant) -> Step {
        let Some((since, hidden)) = self.held else {
            return Step::Released;
        };
        if hidden {
            if q {
                return Step::Holding;
            }
            self.held = None;
            return Step::Quit;
        }
        if !(q && command) {
            self.held = None;
            return Step::Released;
        }
        if now.saturating_duration_since(since) >= HOLD {
            self.held = Some((since, true));
            return Step::Hide;
        }
        Step::Holding
    }
}

/// Takes a Quit that ⌘Q sent, when it is to be held: true when it was handled here (a hold
/// began, the held key repeated, or a second press came), false when Sid quits as before (the
/// menu was used, `hold` is off, or this is not a Mac).
pub(crate) fn take(hold: bool, cx: &mut App) -> bool {
    #[cfg(target_os = "macos")]
    {
        let Some(key) = macos::quit_key().filter(|_| hold) else {
            return false;
        };
        match cx.default_global::<QuitKeys>().press(Instant::now()) {
            Press::Repeat => {}
            Press::Hold => {
                macos::show_notice(crate::locale::t("Hold ⌘Q to Quit"));
                watch(key, cx);
            }
            Press::Again => {
                macos::hide_windows(false);
                watch(key, cx);
            }
        }
        true
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (hold, cx);
        false
    }
}

/// Reads the keys until the hold ends one way or the other. `key` is the one pressed with ⌘, Q
/// wherever the keyboard's layout has it.
#[cfg(target_os = "macos")]
fn watch(key: u16, cx: &mut App) {
    cx.spawn(async move |cx| {
        loop {
            gpui::Timer::after(POLL).await;
            let (q, command) = macos::keys_down(key);
            let Ok(step) = cx.update(|cx| {
                cx.default_global::<QuitKeys>()
                    .step(q, command, Instant::now())
            }) else {
                return;
            };
            match step {
                Step::Holding => {}
                Step::Hide => macos::hide_windows(true),
                Step::Released => {
                    macos::fade_notice();
                    return;
                }
                Step::Quit => break,
            }
        }
        let _ = cx.update(|cx| crate::app::request_quit(cx));
        // Sid normally ends before this; if something kept it open, its windows come back.
        gpui::Timer::after(STILL_RUNNING).await;
        macos::fade_notice();
        macos::show_windows();
    })
    .detach();
}
