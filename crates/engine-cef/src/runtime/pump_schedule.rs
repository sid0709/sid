//! When CEF wants its work run. On the Mac Sid runs CEF with an external message pump: CEF says
//! when it has work (`CefBrowserProcessHandler::OnScheduleMessagePumpWork`, from any thread), and
//! Sid runs it (`cef::do_message_loop_work`) on the main thread then. Without a request Sid still
//! runs it every `IDLE`, as CEF's own sample app does (`kMaxTimerDelay`, 30 a second), instead of
//! every 10 ms whether CEF has work or not.
//!
//! CEF's request does not end the rest Sid's loop is in: work that comes in the middle of one is done
//! at its end, so that an idle Sid stays idle. While someone waits for what a page answers
//! (`Awaited`), it does: an agent asks its page thousands of things in a run, one after the other,
//! and each answer lay there until the rest was over (38 ms a question in the runs of 2026-12-19 to
//! 12-22, of which the page needed a few).
//!
//! On the other systems CEF runs a message pump of its own and tells nobody when it has work. While
//! an answer is waited for there, CEF's work is run after the shortest rest, one time after the other,
//! until the answer is found (on Windows a question took two or three turns of 17 ms, 2026-12-24).

use std::{
    future::{Future, poll_fn},
    pin::Pin,
    sync::{Mutex, PoisonError},
    task::{Poll, Waker},
    time::{Duration, Instant},
};

/// The longest wait between two runs of CEF's work.
pub const IDLE: Duration = Duration::from_millis(33);
/// The shortest: a request for work at once still lets the application update between runs.
const SOONEST: Duration = Duration::from_millis(2);

struct Schedule {
    /// Whether CEF says when it has work (`request`).
    told: bool,
    /// The earliest time CEF asked its work to be run at, since the last run.
    due: Option<Instant>,
    /// How many answers of pages are waited for.
    awaited: usize,
    /// What ends the rest the loop is in (`called`).
    sleeper: Option<Waker>,
}

impl Schedule {
    /// Whether CEF has work now that an answer someone waits for may hang on, or may have it and
    /// would not say.
    fn pressing(&self, now: Instant) -> bool {
        self.awaited > 0 && (!self.told || self.due.is_some_and(|at| at <= now))
    }
}

static SCHEDULE: Mutex<Schedule> = Mutex::new(Schedule {
    told: cfg!(target_os = "macos"),
    due: None,
    awaited: 0,
    sleeper: None,
});

fn schedule() -> std::sync::MutexGuard<'static, Schedule> {
    SCHEDULE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Changes the schedule, and ends the loop's rest when that makes its work pressing. The loop is woken
/// after the schedule is let go: it looks at it again.
fn change(now: Instant, change: impl FnOnce(&mut Schedule)) {
    let sleeper = {
        let mut schedule = schedule();
        change(&mut schedule);
        if schedule.pressing(now) {
            schedule.sleeper.take()
        } else {
            None
        }
    };
    if let Some(sleeper) = sleeper {
        sleeper.wake();
    }
}

/// CEF asks for its work to be run in `delay_ms` (now, when 0 or less).
pub(crate) fn request(delay_ms: i64, now: Instant) {
    let at = now + Duration::from_millis(u64::try_from(delay_ms).unwrap_or(0));
    change(now, |schedule| {
        if schedule.due.is_none_or(|current| at < current) {
            schedule.due = Some(at);
        }
    });
}

/// The work is about to run: what was asked for until now is being done.
pub(crate) fn running() {
    schedule().due = None;
}

/// How long to wait before the next run: until the time CEF asked for, or `IDLE` without a request.
pub(crate) fn wait(now: Instant) -> Duration {
    schedule()
        .due
        .map_or(IDLE, |at| at.saturating_duration_since(now).min(IDLE))
        .max(SOONEST)
}

/// An answer of a page that someone waits for. As long as it lives, CEF's work is done when it comes.
pub(crate) struct Awaited(());

impl Awaited {
    pub(crate) fn new() -> Self {
        // Work that came before the question is not asked for again by CEF until it has run.
        change(Instant::now(), |schedule| schedule.awaited += 1);
        Self(())
    }
}

impl Drop for Awaited {
    fn drop(&mut self) {
        schedule().awaited -= 1;
    }
}

/// Rests `wait` before the next run, `timer` making what waits for a time. The shortest wait is kept whatever comes, so
/// that the application updates between two runs; the rest of it ends early for work an answer someone waits for may
/// hang on.
pub(crate) async fn rest<T: Future + Unpin>(wait: Duration, timer: impl Fn(Duration) -> T) {
    let first = wait.min(SOONEST);
    timer(first).await;
    if wait == first {
        return;
    }
    let mut left = timer(wait - first);
    poll_fn(|cx| {
        let over = called(cx.waker(), Instant::now()) || Pin::new(&mut left).poll(cx).is_ready();
        if over { Poll::Ready(()) } else { Poll::Pending }
    })
    .await;
}

/// Whether the loop's rest is over before its time. When it is not, `waker` is called as soon as it is.
fn called(waker: &Waker, now: Instant) -> bool {
    let mut schedule = schedule();
    let pressing = schedule.pressing(now);
    schedule.sleeper = (!pressing).then(|| waker.clone());
    pressing
}

#[cfg(test)]
mod tests {
    use std::{
        cell::{Cell, RefCell},
        rc::Rc,
        sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        },
        task::{Context, Wake},
    };

    use super::*;

    /// Counts how often the loop is woken.
    #[derive(Default)]
    struct Bell(AtomicUsize);

    impl Wake for Bell {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    /// The schedule is the process's: one test at a time reads it. Pages of other tests ask nothing.
    static ONE: Mutex<()> = Mutex::new(());

    /// The one test, with a CEF that says when it has work, as on the Mac, or one that does not.
    fn one(told: bool) -> std::sync::MutexGuard<'static, ()> {
        let one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        schedule().told = told;
        one
    }

    #[test]
    fn an_answer_nobody_tells_of_is_looked_for_after_each_shortest_rest() {
        let _one = one(false);
        let (bell, now) = (Arc::new(Bell::default()), Instant::now());
        let waker = Waker::from(bell.clone());
        running();
        assert!(
            !called(&waker, now),
            "nobody waits: the rest is as long as it is"
        );
        let answer = Awaited::new();
        assert_eq!(bell.0.load(Ordering::SeqCst), 1, "the rest it is in ends");
        for _ in 0..3 {
            assert!(called(&waker, now), "and each one after it");
            running();
        }
        drop(answer);
        assert!(!called(&waker, now));
    }

    #[test]
    fn an_answer_someone_waits_for_does_not_lie_until_the_rest_is_over() {
        let _one = one(true);
        let (bell, now) = (Arc::new(Bell::default()), Instant::now());
        let waker = Waker::from(bell.clone());
        let rung = || bell.0.load(Ordering::SeqCst);
        running();
        // Nobody waits: work that comes is done at the end of the rest, as an idle browser's is.
        assert!(!called(&waker, now));
        request(0, now);
        assert_eq!(rung(), 0);
        assert!(!called(&waker, now));
        // A page is asked something: what CEF had to do already is done now, the question may hang on it.
        let answer = Awaited::new();
        assert_eq!(rung(), 1);
        assert!(called(&waker, now), "the rest is over");
        running();
        // CEF has the answer, in the middle of the next rest.
        assert!(!called(&waker, now));
        assert_eq!(rung(), 1);
        request(0, now);
        assert_eq!(rung(), 2);
        // One rest is ended once, whatever else comes.
        request(0, now);
        assert_eq!(rung(), 2);
        running();
        // Work for later leaves the loop at rest.
        assert!(!called(&waker, now));
        request(20, now);
        assert_eq!(rung(), 2);
        assert!(!called(&waker, now));
        // Two were asked: as long as one is waited for the loop is quick.
        let second = Awaited::new();
        drop(answer);
        request(0, now);
        assert_eq!(rung(), 3);
        running();
        drop(second);
        assert!(!called(&waker, now));
        request(0, now);
        assert_eq!(rung(), 3, "nobody waits any more");
        running();
    }

    #[test]
    fn the_rest_ends_for_an_answer_but_never_before_the_application_had_its_turn() {
        /// A timer that is over when the test says so.
        struct Alarm(Rc<Cell<bool>>);
        impl Future for Alarm {
            type Output = ();
            fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<()> {
                if self.0.get() { Poll::Ready(()) } else { Poll::Pending }
            }
        }
        let _one = one(true);
        let asleep = |wait: Duration| {
            let alarms = Rc::new(RefCell::new(Vec::<(Duration, Rc<Cell<bool>>)>::new()));
            let made = alarms.clone();
            let rest = Box::pin(rest(wait, move |time| {
                let over = Rc::new(Cell::new(false));
                made.borrow_mut().push((time, over.clone()));
                Alarm(over)
            }));
            (rest, alarms)
        };
        let mut cx = Context::from_waker(Waker::noop());
        running();
        let answer = Awaited::new();
        request(0, Instant::now());
        // Work waits already: the application still gets its two milliseconds.
        let (mut rest, alarms) = asleep(IDLE);
        assert!(rest.as_mut().poll(&mut cx).is_pending());
        assert_eq!(alarms.borrow()[0].0, SOONEST);
        alarms.borrow()[0].1.set(true);
        assert!(rest.as_mut().poll(&mut cx).is_ready());
        running();
        // Nothing yet: it rests on, and ends when the answer comes.
        let (mut rest, alarms) = asleep(IDLE);
        assert!(rest.as_mut().poll(&mut cx).is_pending());
        alarms.borrow()[0].1.set(true);
        assert!(rest.as_mut().poll(&mut cx).is_pending());
        assert_eq!(alarms.borrow()[1].0, IDLE - SOONEST);
        request(0, Instant::now());
        assert!(rest.as_mut().poll(&mut cx).is_ready());
        running();
        drop(answer);
        // Nobody waits: its time is its time, and the shortest rest has one alarm.
        let (mut rest, alarms) = asleep(IDLE);
        assert!(rest.as_mut().poll(&mut cx).is_pending());
        alarms.borrow()[0].1.set(true);
        assert!(rest.as_mut().poll(&mut cx).is_pending());
        request(0, Instant::now());
        assert!(rest.as_mut().poll(&mut cx).is_pending());
        alarms.borrow()[1].1.set(true);
        assert!(rest.as_mut().poll(&mut cx).is_ready());
        let (mut rest, alarms) = asleep(SOONEST);
        assert!(rest.as_mut().poll(&mut cx).is_pending());
        alarms.borrow()[0].1.set(true);
        assert!(rest.as_mut().poll(&mut cx).is_ready());
        assert_eq!(alarms.borrow().len(), 1);
        running();
    }

    #[test]
    fn work_runs_when_cef_asks_and_at_least_thirty_times_a_second() {
        // One test, since the schedule is the process's.
        let _one = one(true);
        let now = Instant::now();
        running();
        assert_eq!(wait(now), IDLE);
        request(5, now);
        request(20, now);
        assert_eq!(wait(now), Duration::from_millis(5));
        request(0, now);
        assert_eq!(wait(now), SOONEST);
        running();
        request(500, now);
        assert_eq!(wait(now), IDLE, "a far request waits no longer than IDLE");
        running();
        request(-3, now);
        assert_eq!(wait(now), SOONEST);
        running();
    }
}
