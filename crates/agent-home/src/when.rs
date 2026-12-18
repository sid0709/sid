//! The times Full Agent says, on the person's clock: how long ago something was asked, how long a run has
//! worked, and when an event or a scheduled task comes ("Today 3:00 PM", "Tomorrow 8:00 AM", "Mon 8:00 AM").

use time::{Date, OffsetDateTime, UtcOffset};

const MINUTE: u64 = 60_000;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;

/// How long ago a moment was: "just now", "5 min ago", "2 h ago", "yesterday", "3 days ago".
pub(crate) fn ago(now_ms: u64, at_ms: u64) -> String {
    let past = now_ms.saturating_sub(at_ms);
    match past {
        _ if past < MINUTE => "just now".into(),
        _ if past < HOUR => format!("{} min ago", past / MINUTE),
        _ if past < DAY => format!("{} h ago", past / HOUR),
        _ if past < 2 * DAY => "yesterday".into(),
        _ => format!("{} days ago", past / DAY),
    }
}

/// How long something has gone on: "under a minute", "12 min", "1 h 5 min".
pub(crate) fn lasted(now_ms: u64, since_ms: u64) -> String {
    let minutes = now_ms.saturating_sub(since_ms) / MINUTE;
    match minutes {
        0 => "under a minute".into(),
        1..60 => format!("{minutes} min"),
        _ if minutes.is_multiple_of(60) => format!("{} h", minutes / 60),
        _ => format!("{} h {} min", minutes / 60, minutes % 60),
    }
}

/// The time on the clock: "3:00 PM".
pub(crate) fn clock(at_ms: u64, offset: UtcOffset) -> String {
    let at = local(at_ms, offset);
    let hour = at.hour();
    let half = if hour >= 12 { "PM" } else { "AM" };
    let twelve = if hour.is_multiple_of(12) {
        12
    } else {
        hour % 12
    };
    format!("{twelve}:{:02} {half}", at.minute())
}

/// The weekday of a moment, in full: "Thursday".
pub(crate) fn weekday(at_ms: u64, offset: UtcOffset) -> String {
    local(at_ms, offset).date().weekday().to_string()
}

/// The date of a moment as the head of the rail says it: "17 December".
pub(crate) fn date_long(at_ms: u64, offset: UtcOffset) -> String {
    let date = local(at_ms, offset).date();
    format!("{} {}", date.day(), date.month())
}

/// The day of a moment as the rail says it: "Today", "Tomorrow", a weekday within the week, else the date.
pub(crate) fn day(now_ms: u64, at_ms: u64, offset: UtcOffset) -> String {
    let today = local(now_ms, offset).date();
    let date = local(at_ms, offset).date();
    let days = (date - today).whole_days();
    match days {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        -1 => "Yesterday".into(),
        2..7 => short_weekday(date).into(),
        _ => format!("{} {}", short_month(date), date.day()),
    }
}

/// A moment with its day: "Today 3:00 PM".
pub(crate) fn day_time(now_ms: u64, at_ms: u64, offset: UtcOffset) -> String {
    format!("{} {}", day(now_ms, at_ms, offset), clock(at_ms, offset))
}

/// When an event is: "Now · until 11:00 AM", "Today 3:00 PM – 4:00 PM", "All day · Tomorrow".
pub(crate) fn event(
    now_ms: u64,
    starts_ms: u64,
    ends_ms: u64,
    all_day: bool,
    offset: UtcOffset,
) -> String {
    if all_day {
        // An event of the whole day may have begun: it is today's then.
        return format!("All day · {}", day(now_ms, starts_ms.max(now_ms), offset));
    }
    if starts_ms <= now_ms {
        return format!("Now · until {}", clock(ends_ms, offset));
    }
    format!(
        "{} – {}",
        day_time(now_ms, starts_ms, offset),
        clock(ends_ms, offset)
    )
}

/// The minute of the day a moment is at on the clock, when it is on the same day as `now_ms`.
pub(crate) fn minute_today(now_ms: u64, at_ms: u64, offset: UtcOffset) -> Option<f64> {
    let at = local(at_ms, offset);
    (at.date() == local(now_ms, offset).date())
        .then(|| f64::from(at.hour()) * 60.0 + f64::from(at.minute()))
}

fn local(ms: u64, offset: UtcOffset) -> OffsetDateTime {
    let nanos = i128::from(ms) * 1_000_000;
    OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
        .to_offset(offset)
}

fn short_weekday(date: Date) -> &'static str {
    match date.weekday() {
        time::Weekday::Monday => "Mon",
        time::Weekday::Tuesday => "Tue",
        time::Weekday::Wednesday => "Wed",
        time::Weekday::Thursday => "Thu",
        time::Weekday::Friday => "Fri",
        time::Weekday::Saturday => "Sat",
        time::Weekday::Sunday => "Sun",
    }
}

fn short_month(date: Date) -> &'static str {
    match date.month() {
        time::Month::January => "Jan",
        time::Month::February => "Feb",
        time::Month::March => "Mar",
        time::Month::April => "Apr",
        time::Month::May => "May",
        time::Month::June => "Jun",
        time::Month::July => "Jul",
        time::Month::August => "Aug",
        time::Month::September => "Sep",
        time::Month::October => "Oct",
        time::Month::November => "Nov",
        time::Month::December => "Dec",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tuesday 15 December 2026, 10:00 in Seoul (UTC+9).
    const NOW: u64 = 1_797_296_400_000;

    fn seoul() -> UtcOffset {
        UtcOffset::from_hms(9, 0, 0).unwrap()
    }

    #[test]
    fn the_test_clock_is_tuesday_morning_in_seoul() {
        assert_eq!(clock(NOW, seoul()), "10:00 AM");
        assert_eq!(day(NOW, NOW, seoul()), "Today");
        assert_eq!(short_weekday(local(NOW, seoul()).date()), "Tue");
    }

    #[test]
    fn how_long_ago_and_how_long_for() {
        assert_eq!(ago(NOW, NOW - 20_000), "just now");
        assert_eq!(ago(NOW, NOW - 5 * MINUTE), "5 min ago");
        assert_eq!(ago(NOW, NOW - 3 * HOUR), "3 h ago");
        assert_eq!(ago(NOW, NOW - 30 * HOUR), "yesterday");
        assert_eq!(ago(NOW, NOW - 4 * DAY), "4 days ago");
        assert_eq!(lasted(NOW, NOW - 30_000), "under a minute");
        assert_eq!(lasted(NOW, NOW - 12 * MINUTE), "12 min");
        assert_eq!(lasted(NOW, NOW - 2 * HOUR), "2 h");
        assert_eq!(lasted(NOW, NOW - 65 * MINUTE), "1 h 5 min");
    }

    #[test]
    fn a_moment_says_its_day_by_name_within_the_week_and_by_date_after() {
        assert_eq!(day_time(NOW, NOW + 5 * HOUR, seoul()), "Today 3:00 PM");
        assert_eq!(day_time(NOW, NOW + 22 * HOUR, seoul()), "Tomorrow 8:00 AM");
        assert_eq!(day_time(NOW, NOW + 3 * DAY, seoul()), "Fri 10:00 AM");
        assert_eq!(day_time(NOW, NOW + 9 * DAY, seoul()), "Dec 24 10:00 AM");
        assert_eq!(day(NOW, NOW - 12 * HOUR, seoul()), "Yesterday");
        // Midnight and noon on a twelve-hour clock.
        assert_eq!(clock(NOW + 14 * HOUR, seoul()), "12:00 AM");
        assert_eq!(clock(NOW + 2 * HOUR, seoul()), "12:00 PM");
    }

    #[test]
    fn an_event_says_when_it_ends_while_it_goes_on() {
        assert_eq!(
            event(NOW, NOW - HOUR, NOW + HOUR, false, seoul()),
            "Now · until 11:00 AM"
        );
        assert_eq!(
            event(NOW, NOW + 5 * HOUR, NOW + 6 * HOUR, false, seoul()),
            "Today 3:00 PM – 4:00 PM"
        );
        assert_eq!(
            event(NOW, NOW - 10 * HOUR, NOW + 14 * HOUR, true, seoul()),
            "All day · Today"
        );
        assert_eq!(
            event(NOW, NOW + 14 * HOUR, NOW + 38 * HOUR, true, seoul()),
            "All day · Tomorrow"
        );
    }

    #[test]
    fn a_moment_has_a_minute_on_today_s_timeline_only_when_it_is_today() {
        assert_eq!(
            minute_today(NOW, NOW + 5 * HOUR, seoul()),
            Some(15.0 * 60.0)
        );
        assert_eq!(minute_today(NOW, NOW + 22 * HOUR, seoul()), None);
    }
}
