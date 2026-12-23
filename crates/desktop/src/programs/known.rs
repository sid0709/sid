//! The Python the programs run with, looked for once and kept. Looking for it starts other programs
//! and takes a second or more, which the window never waits for.

use std::{
    panic::{self, AssertUnwindSafe},
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use super::{find, python::Python};

/// How long a run waits for the answer.
const PATIENCE: Duration = Duration::from_secs(30);
/// How long after none was found it is looked for again: the person may have installed one.
const AGAIN: Duration = Duration::from_secs(60);

static KNOWN: Known = Known::new();

/// The Python programs run with; none when there is none. On the window's thread it is what is known
/// at that moment, and it is looked for meanwhile; any other thread waits for the answer.
pub(super) fn python() -> Option<Arc<Python>> {
    // SAFETY: the call takes nothing and reads which thread this is.
    let window = unsafe { libc::pthread_main_np() } != 0;
    KNOWN.python(!window, find::look)
}

struct Known {
    state: Mutex<State>,
    told: Condvar,
}

struct State {
    python: Option<Arc<Python>>,
    /// When it was looked for last.
    looked: Option<Instant>,
    looking: bool,
}

impl State {
    /// Whether it is to be looked for: for the first time, again after a while when none was there,
    /// and at once when the one that was is gone, as after an update of it.
    fn due(&self) -> bool {
        match &self.python {
            Some(python) => !python.program.exists(),
            None => self.looked.is_none_or(|at| at.elapsed() >= AGAIN),
        }
    }
}

impl Known {
    const fn new() -> Self {
        Self {
            state: Mutex::new(State {
                python: None,
                looked: None,
                looking: false,
            }),
            told: Condvar::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn python(
        &'static self,
        waits: bool,
        look: fn(&dyn Fn(Option<Python>)),
    ) -> Option<Arc<Python>> {
        let mut state = self.lock();
        if !state.looking && state.due() {
            state.looking = true;
            state.python = None;
            let looks = thread::Builder::new().name("sid-python".into());
            let started = looks.spawn(move || {
                let told =
                    panic::catch_unwind(AssertUnwindSafe(|| look(&|python| self.tell(python))));
                // Whoever waits is not left waiting by a look that broke off.
                if told.is_err() && self.lock().looking {
                    self.tell(None);
                }
            });
            if started.is_err() {
                state.looking = false;
            }
        }
        if waits {
            let waited = self
                .told
                .wait_timeout_while(state, PATIENCE, |state| state.looking);
            state = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
        state.python.clone()
    }

    fn tell(&self, python: Option<Python>) {
        let mut state = self.lock();
        state.python = python.map(Arc::new);
        state.looked = Some(Instant::now());
        state.looking = false;
        self.told.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn known() -> &'static Known {
        Box::leak(Box::new(Known::new()))
    }

    /// One that is there as long as the test's own program is.
    fn there(version: [u32; 3]) -> Python {
        Python {
            program: std::env::current_exe().unwrap(),
            version,
            ..Python::default()
        }
    }

    #[test]
    fn the_window_is_not_held_up_and_everybody_else_waits_for_the_answer() {
        static LOOKS: AtomicUsize = AtomicUsize::new(0);
        fn slow(tell: &dyn Fn(Option<Python>)) {
            LOOKS.fetch_add(1, Ordering::SeqCst);
            thread::sleep(Duration::from_millis(300));
            tell(Some(there([3, 12, 0])));
            thread::sleep(Duration::from_millis(300));
            tell(Some(there([3, 12, 1])));
        }
        let known = known();
        let started = Instant::now();
        assert!(known.python(false, slow).is_none());
        assert!(known.python(false, slow).is_none());
        assert!(started.elapsed() < Duration::from_millis(200));
        let first = known.python(true, slow).unwrap();
        assert_eq!(first.version, [3, 12, 0], "the first word is enough");
        assert!(known.python(false, slow).is_some());
        while known.python(true, slow).unwrap().version != [3, 12, 1] {
            assert!(started.elapsed() < Duration::from_secs(20));
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(LOOKS.load(Ordering::SeqCst), 1, "it is looked for once");
    }

    #[test]
    fn it_is_looked_for_again_when_it_is_gone_and_not_at_once_when_there_was_none() {
        static LOOKS: AtomicUsize = AtomicUsize::new(0);
        fn none(tell: &dyn Fn(Option<Python>)) {
            LOOKS.fetch_add(1, Ordering::SeqCst);
            tell(None);
        }
        fn gone(tell: &dyn Fn(Option<Python>)) {
            LOOKS.fetch_add(1, Ordering::SeqCst);
            tell(Some(Python {
                program: "/no such python".into(),
                ..Python::default()
            }));
        }
        let known = known();
        assert!(known.python(true, none).is_none() && known.python(true, none).is_none());
        assert_eq!(LOOKS.load(Ordering::SeqCst), 1);
        known.lock().looked = Instant::now().checked_sub(AGAIN);
        assert!(known.python(true, gone).is_some());
        assert!(
            known
                .python(true, |tell| tell(Some(there([3, 9, 6]))))
                .is_some()
        );
        assert_eq!(known.python(true, none).unwrap().version, [3, 9, 6]);
        assert_eq!(LOOKS.load(Ordering::SeqCst), 2);
        // One that is gone is not given to anybody while another is looked for.
        known.tell(Some(Python {
            program: "/no such python".into(),
            ..Python::default()
        }));
        fn slow(tell: &dyn Fn(Option<Python>)) {
            thread::sleep(Duration::from_millis(100));
            tell(Some(there([3, 13, 0])));
        }
        assert!(known.python(false, slow).is_none());
        assert_eq!(known.python(true, slow).unwrap().version, [3, 13, 0]);
    }

    #[test]
    fn a_look_that_breaks_off_leaves_nobody_waiting() {
        let known = known();
        let started = Instant::now();
        assert!(known.python(true, |_| panic!("on purpose")).is_none());
        assert!(started.elapsed() < Duration::from_secs(10));
        // What it told before is known all the same.
        fn told(tell: &dyn Fn(Option<Python>)) {
            tell(Some(there([3, 12, 0])));
            panic!("on purpose");
        }
        known.lock().looked = Instant::now().checked_sub(AGAIN);
        assert!(known.python(true, told).is_some());
        thread::sleep(Duration::from_millis(200));
        assert_eq!(known.python(true, told).unwrap().version, [3, 12, 0]);
    }
}
