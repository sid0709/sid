//! The windows the capture setting has hidden, and what the system lets be done with each.
//!
//! macOS 27 lets a window be hidden from screen capture once. After the window is shown again
//! the system goes on saying it is hidden (`sharingType` stays `none`), and a request to hide
//! it again is dropped as a request for what the window already is. So the window stays visible
//! to capture while the setting says it is hidden. Older systems take every request.
//!
//! Nothing here assumes which of the two it is talking to. A window is hidden when the
//! application has it and the setting is on; shown again when the setting goes off; and what
//! the system says right after that tells whether the window can be hidden again.

use std::{
    collections::{HashMap, hash_map::Entry},
    hash::Hash,
};

/// What a window shares when it is hidden from capture.
pub(super) const NONE: usize = 0;

/// A window, as far as the setting is concerned.
pub(super) trait Window {
    /// What the system says the window shares: `NONE`, or how much of it others may read.
    fn sharing(&self) -> usize;
    fn set_sharing(&self, sharing: usize);
}

/// A way back to a window that may be gone by then.
pub(super) trait Handle {
    /// Runs `with` on the window and returns true, or returns false when the window is gone.
    fn with(&self, with: &mut dyn FnMut(&dyn Window)) -> bool;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// Visible to capture, and the system takes a request to hide it.
    Shown,
    /// Hidden by the setting.
    Hidden,
    /// Visible to capture, and the system takes no request to hide it again.
    Stuck,
}

struct Tracked<H> {
    handle: H,
    /// What the window shared before the setting hid it.
    original: usize,
    state: State,
}

/// The windows the setting has had a hand in, by what the application calls each.
pub(super) struct Tracker<K, H> {
    windows: HashMap<K, Tracked<H>>,
}

impl<K, H> Default for Tracker<K, H> {
    fn default() -> Self {
        Self {
            windows: HashMap::new(),
        }
    }
}

impl<K: Copy + Eq + Hash, H: Handle> Tracker<K, H> {
    /// Lets go of the windows that are gone, so that a window which takes the name of one of
    /// them is taken for a new window.
    pub(super) fn forget_gone(&mut self) {
        self.windows
            .retain(|_, tracked| tracked.handle.with(&mut |_| {}));
    }

    /// Hides `window`, which the application has now under the name `key`; `handle` makes a way
    /// back to it for when it is shown again. False when it stays visible to capture.
    pub(super) fn hide(&mut self, key: K, window: &dyn Window, handle: impl FnOnce() -> H) -> bool {
        let tracked = match self.windows.entry(key) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => {
                let original = window.sharing();
                // Hidden before the setting got to it: not the setting's to show again.
                if original == NONE {
                    return true;
                }
                entry.insert(Tracked {
                    handle: handle(),
                    original,
                    state: State::Shown,
                })
            }
        };
        match tracked.state {
            State::Shown => {
                window.set_sharing(NONE);
                tracked.state = State::Hidden;
                true
            }
            State::Hidden => true,
            State::Stuck => false,
        }
    }

    /// Shows the windows the setting hid. A window the system still calls hidden afterward is
    /// one it will not hide again.
    pub(super) fn show(&mut self) {
        self.forget_gone();
        for tracked in self
            .windows
            .values_mut()
            .filter(|tracked| tracked.state == State::Hidden)
        {
            let original = tracked.original;
            let mut stuck = false;
            tracked.handle.with(&mut |window| {
                window.set_sharing(original);
                stuck = window.sharing() == NONE;
            });
            tracked.state = if stuck { State::Stuck } else { State::Shown };
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use super::*;

    const READ_ONLY: usize = 1;

    /// A window of a system that takes every request (`sticky` false) or of macOS 27 (true).
    #[derive(Clone)]
    struct Fake {
        /// What capture sees.
        shared: Rc<Cell<usize>>,
        /// What the window answers when asked.
        says: Rc<Cell<usize>>,
        sticky: bool,
        gone: Rc<Cell<bool>>,
        requests: Rc<Cell<usize>>,
    }

    impl Fake {
        fn new(sticky: bool) -> Self {
            Self::saying(READ_ONLY, sticky)
        }

        fn saying(sharing: usize, sticky: bool) -> Self {
            Self {
                shared: Rc::new(Cell::new(sharing)),
                says: Rc::new(Cell::new(sharing)),
                sticky,
                gone: Rc::new(Cell::new(false)),
                requests: Rc::new(Cell::new(0)),
            }
        }
    }

    impl Window for Fake {
        fn sharing(&self) -> usize {
            self.says.get()
        }

        fn set_sharing(&self, sharing: usize) {
            self.requests.set(self.requests.get() + 1);
            // A request for what the window says it is already is dropped.
            if sharing == self.says.get() {
                return;
            }
            self.shared.set(sharing);
            if !self.sticky || sharing == NONE {
                self.says.set(sharing);
            }
        }
    }

    impl Handle for Fake {
        fn with(&self, with: &mut dyn FnMut(&dyn Window)) -> bool {
            if self.gone.get() {
                return false;
            }
            with(self);
            true
        }
    }

    fn hide(tracker: &mut Tracker<usize, Fake>, key: usize, window: &Fake) -> bool {
        tracker.hide(key, window, || window.clone())
    }

    #[test]
    fn a_window_can_be_hidden_and_shown_over_and_over_when_the_system_takes_every_request() {
        let window = Fake::new(false);
        let mut tracker = Tracker::default();
        for _ in 0..3 {
            assert!(hide(&mut tracker, 1, &window));
            assert_eq!(window.shared.get(), NONE);
            tracker.show();
            assert_eq!(window.shared.get(), READ_ONLY);
        }
    }

    #[test]
    fn a_window_hidden_a_second_time_stays_visible_on_macos_27_and_is_said_to_be() {
        let window = Fake::new(true);
        let mut tracker = Tracker::default();

        assert!(hide(&mut tracker, 1, &window));
        assert_eq!(window.shared.get(), NONE);

        // Off: capture sees it again, though the window still says it is hidden.
        tracker.show();
        assert_eq!(window.shared.get(), READ_ONLY);
        assert_eq!(window.sharing(), NONE);

        // On again: the system drops the request, and the setting says so.
        assert!(!hide(&mut tracker, 1, &window));
        assert_eq!(window.shared.get(), READ_ONLY);

        // Off once more has nothing to show, and the window is still reported.
        let requests = window.requests.get();
        tracker.show();
        assert_eq!(window.requests.get(), requests);
        assert!(!hide(&mut tracker, 1, &window));
    }

    #[test]
    fn a_window_that_is_new_is_hidden_when_an_old_one_cannot_be() {
        let old = Fake::new(true);
        let mut tracker = Tracker::default();
        assert!(hide(&mut tracker, 1, &old));
        tracker.show();

        let new = Fake::new(true);
        assert!(!hide(&mut tracker, 1, &old));
        assert!(hide(&mut tracker, 2, &new));
        assert_eq!(new.shared.get(), NONE);
        assert_eq!(old.shared.get(), READ_ONLY);
    }

    #[test]
    fn a_window_that_was_hidden_before_the_setting_got_to_it_is_left_as_it_is() {
        let window = Fake::saying(NONE, true);
        let mut tracker = Tracker::default();
        assert!(hide(&mut tracker, 1, &window));
        tracker.show();
        assert_eq!(window.shared.get(), NONE);
        assert_eq!(window.requests.get(), 0);
    }

    #[test]
    fn a_window_hidden_again_while_it_is_hidden_is_asked_once() {
        let window = Fake::new(false);
        let mut tracker = Tracker::default();
        assert!(hide(&mut tracker, 1, &window));
        assert!(hide(&mut tracker, 1, &window));
        assert_eq!(window.requests.get(), 1);
    }

    #[test]
    fn a_window_that_takes_the_place_of_one_that_is_gone_is_a_new_window() {
        let old = Fake::new(true);
        let mut tracker = Tracker::default();
        assert!(hide(&mut tracker, 1, &old));
        tracker.show();
        assert!(!hide(&mut tracker, 1, &old));

        // The old window is closed, and a new one is made where it was.
        old.gone.set(true);
        tracker.forget_gone();
        let new = Fake::new(true);
        assert!(hide(&mut tracker, 1, &new));
        assert_eq!(new.shared.get(), NONE);
    }

    #[test]
    fn a_window_that_is_gone_when_the_setting_goes_off_is_not_asked_anything() {
        let window = Fake::new(false);
        let mut tracker = Tracker::default();
        assert!(hide(&mut tracker, 1, &window));
        window.gone.set(true);
        let requests = window.requests.get();
        tracker.show();
        assert_eq!(window.requests.get(), requests);
    }
}
