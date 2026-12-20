//! The pages' lock, and the check that no thread asks for it twice. The lock is not reentrant: a
//! thread that holds it and asks again waits for itself for good, which for the window's thread
//! is a window that stops answering. Settings drawn in GPUI is drawn while the lock is held
//! (`Pages::with_snapshot`), so what it reads along the way must not need the lock: those reads
//! (the agent's view, the probes' answers) are kept out of it. Should one ever need it, the thread
//! panics at once and says so.

use std::{
    cell::RefCell,
    ops::{Deref, DerefMut},
    sync::MutexGuard,
};

use super::{Pages, State};

thread_local! {
    /// The locks this thread holds, by the address of the state each guards.
    static HELD: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// The state of the pages, with its lock held until this is dropped.
pub(super) struct Locked<'a> {
    guard: MutexGuard<'a, State>,
    key: usize,
}

impl Pages {
    pub(super) fn lock(&self) -> Locked<'_> {
        let key = std::sync::Arc::as_ptr(&self.state) as usize;
        let again = HELD.with(|held| held.borrow().contains(&key));
        assert!(
            !again,
            "the pages' lock was taken twice on one thread: what is drawn while it is held may not ask for it"
        );
        let guard = self.state.lock().unwrap_or_else(|error| error.into_inner());
        HELD.with(|held| held.borrow_mut().push(key));
        Locked { guard, key }
    }
}

impl Deref for Locked<'_> {
    type Target = State;

    fn deref(&self) -> &State {
        &self.guard
    }
}

impl DerefMut for Locked<'_> {
    fn deref_mut(&mut self) -> &mut State {
        &mut self.guard
    }
}

impl Drop for Locked<'_> {
    fn drop(&mut self) {
        HELD.with(|held| {
            let mut held = held.borrow_mut();
            if let Some(at) = held.iter().rposition(|key| *key == self.key) {
                held.remove(at);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use browser_core::{AgentSettings, Profile};

    use super::*;
    use crate::agent_settings::AgentHub;

    fn window_pages() -> (tempfile::TempDir, Pages) {
        let folder = tempfile::tempdir().unwrap();
        let hub = AgentHub::start(folder.path(), AgentSettings::default()).unwrap();
        let pages = Pages::stand(hub, &Profile::default(), false, false, true);
        (folder, pages)
    }

    #[test]
    #[should_panic(expected = "taken twice on one thread")]
    fn a_thread_that_asks_twice_is_stopped_and_not_left_waiting_for_itself() {
        let (_folder, pages) = window_pages();
        let _held = pages.lock();
        let _again = pages.lock();
    }

    #[test]
    fn the_lock_is_free_again_once_it_is_let_go() {
        let (_folder, pages) = window_pages();
        pages.with_snapshot(|_| ());
        drop(pages.lock());
        pages.with_snapshot(|_| ());
        // Another window's pages have a lock of their own.
        let (_other_folder, other) = window_pages();
        pages.with_snapshot(|_| other.with_snapshot(|_| ()));
    }

    /// Settings in GPUI is drawn inside `with_snapshot`: what it reads of the pages meanwhile.
    #[test]
    fn what_settings_reads_as_it_is_drawn_does_not_ask_for_the_lock() {
        let (_folder, pages) = window_pages();
        pages.with_snapshot(|_| {
            let view = pages.agent_now(false, false);
            assert!(!view.incognito);
            assert_eq!(pages.probe("webgl2"), None);
            assert!(!pages.take_probed());
        });
    }
}
