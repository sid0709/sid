//! When CEF wants its work run. On the Mac Sid runs CEF with an external message pump: CEF says
//! when it has work (`CefBrowserProcessHandler::OnScheduleMessagePumpWork`, from any thread), and
//! Sid runs it (`cef::do_message_loop_work`) on the main thread then. Without a request Sid still
//! runs it every `IDLE`, as CEF's own sample app does (`kMaxTimerDelay`, 30 a second), instead of
//! every 10 ms whether CEF has work or not.

use std::{
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

/// The longest wait between two runs of CEF's work.
pub const IDLE: Duration = Duration::from_millis(33);
/// The shortest: a request for work at once still lets the application update between runs.
const SOONEST: Duration = Duration::from_millis(2);

/// The earliest time CEF asked its work to be run at, since the last run.
static DUE: Mutex<Option<Instant>> = Mutex::new(None);

fn due() -> std::sync::MutexGuard<'static, Option<Instant>> {
    DUE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// CEF asks for its work to be run in `delay_ms` (now, when 0 or less).
pub(crate) fn request(delay_ms: i64, now: Instant) {
    let at = now + Duration::from_millis(u64::try_from(delay_ms).unwrap_or(0));
    let mut due = due();
    if due.is_none_or(|current| at < current) {
        *due = Some(at);
    }
}

/// The work is about to run: what was asked for until now is being done.
pub(crate) fn running() {
    *due() = None;
}

/// How long to wait before the next run: until the time CEF asked for, or `IDLE` without a request.
pub(crate) fn wait(now: Instant) -> Duration {
    due()
        .map_or(IDLE, |at| at.saturating_duration_since(now).min(IDLE))
        .max(SOONEST)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_runs_when_cef_asks_and_at_least_thirty_times_a_second() {
        // One test, since the schedule is the process's.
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
