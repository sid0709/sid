//! The local time of a log line: the hour to the millisecond, the day when it changes, and the
//! zone in the file's first line. The zone's offset is read from the system on the main thread
//! (`refresh`) and kept for the threads that write lines, which may be any.

use std::{
    sync::atomic::{AtomicI32, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use time::{OffsetDateTime, UtcOffset};

/// Seconds east of UTC, as the system said at the last `refresh`.
static OFFSET: AtomicI32 = AtomicI32::new(0);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Day {
    year: i32,
    month: u8,
    day: u8,
}

pub(super) struct Now {
    pub(super) day: Day,
    at: OffsetDateTime,
    offset: i32,
}

impl Now {
    /// `2026-12-20`
    pub(super) fn date(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}",
            self.day.year, self.day.month, self.day.day
        )
    }

    /// `22:08:58.199`
    pub(super) fn time(&self) -> String {
        format!(
            "{:02}:{:02}:{:02}.{:03}",
            self.at.hour(),
            self.at.minute(),
            self.at.second(),
            self.at.millisecond()
        )
    }

    /// `UTC-06:00`
    pub(super) fn zone(&self) -> String {
        let sign = if self.offset < 0 { '-' } else { '+' };
        let minutes = self.offset.unsigned_abs() / 60;
        format!("UTC{sign}{:02}:{:02}", minutes / 60, minutes % 60)
    }
}

pub(super) fn now() -> Now {
    at(SystemTime::now(), OFFSET.load(Ordering::Relaxed))
}

/// The moment `time` in the zone `offset` seconds east of UTC.
pub(super) fn at(time: SystemTime, offset: i32) -> Now {
    let nanos = match time.duration_since(UNIX_EPOCH) {
        Ok(since) => i128::try_from(since.as_nanos()).unwrap_or(0),
        Err(before) => -i128::try_from(before.duration().as_nanos()).unwrap_or(0),
    };
    let utc =
        OffsetDateTime::from_unix_timestamp_nanos(nanos).unwrap_or(OffsetDateTime::UNIX_EPOCH);
    let (zone, offset) = match UtcOffset::from_whole_seconds(offset) {
        Ok(zone) => (zone, offset),
        Err(_) => (UtcOffset::UTC, 0),
    };
    let at = utc.to_offset(zone);
    Now {
        day: Day {
            year: at.year(),
            month: u8::from(at.month()),
            day: at.day(),
        },
        at,
        offset,
    }
}

/// Reads the zone from the system again: as the log opens, and from time to time while Sid runs
/// (`super::tick`), so that a change of zone or of summer time shows. On the main thread.
pub(super) fn refresh() {
    #[cfg(target_os = "macos")]
    OFFSET.store(macos_offset(), Ordering::Relaxed);
}

#[cfg(target_os = "macos")]
fn macos_offset() -> i32 {
    use cocoa::{
        base::{id, nil},
        foundation::NSAutoreleasePool,
    };
    use objc::{class, msg_send, sel, sel_impl};
    // SAFETY: Class messages to NSTimeZone, whose answer is autoreleased into the pool drained here.
    unsafe {
        let pool = NSAutoreleasePool::new(nil);
        let zone: id = msg_send![class!(NSTimeZone), localTimeZone];
        let seconds: isize = msg_send![zone, secondsFromGMT];
        pool.drain();
        i32::try_from(seconds).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::at;

    #[test]
    fn a_moment_reads_in_the_local_zone() {
        // The start of the agent run of 2026-12-20 that lost its window, in Texas.
        let moment = UNIX_EPOCH + Duration::from_millis(1_797_826_047_250);
        let now = at(moment, -6 * 3600);
        assert_eq!(now.date(), "2026-12-20");
        assert_eq!(now.time(), "22:07:27.250");
        assert_eq!(now.zone(), "UTC-06:00");
        let utc = at(moment, 0);
        assert_eq!(utc.date(), "2026-12-21");
        assert_eq!(utc.time(), "04:07:27.250");
        assert_eq!(utc.zone(), "UTC+00:00");
        assert_ne!(now.day, utc.day);
        assert_eq!(at(moment, 5 * 3600 + 1800).zone(), "UTC+05:30");
    }
}
