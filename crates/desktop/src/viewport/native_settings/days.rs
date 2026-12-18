//! The words of time Settings says: the heading over a day's visits (Today, Yesterday, then the
//! date, and Earlier for pages that have no time), a moment on this device in its own time zone,
//! and how often a task runs.

use browser_core::{Repeat, Weekday};
use time::OffsetDateTime;

use crate::{
    locale::t,
    pages::{date_text, time_text},
};

pub(super) fn heading(at: Option<u64>, now: OffsetDateTime) -> String {
    let Some(then) = at
        .and_then(|seconds| i64::try_from(seconds).ok())
        .and_then(|seconds| OffsetDateTime::from_unix_timestamp(seconds).ok())
        .map(|then| then.to_offset(now.offset()))
    else {
        return t("Earlier").into();
    };
    let (day, today) = (then.date(), now.date());
    match today.to_julian_day() - day.to_julian_day() {
        0 => t("Today").into(),
        1 => t("Yesterday").into(),
        _ if crate::locale::is_korean() => {
            // 2026년 12월 5일 토요일, without the year in this one.
            let weekday = [
                "월요일",
                "화요일",
                "수요일",
                "목요일",
                "금요일",
                "토요일",
                "일요일",
            ][usize::from(day.weekday().number_days_from_monday())];
            let month = u8::from(day.month());
            if day.year() == today.year() {
                format!("{month}월 {}일 {weekday}", day.day())
            } else {
                format!("{}년 {month}월 {}일 {weekday}", day.year(), day.day())
            }
        }
        _ if day.year() == today.year() => {
            format!("{}, {} {}", day.weekday(), day.month(), day.day())
        }
        _ => format!(
            "{}, {} {}, {}",
            day.weekday(),
            day.month(),
            day.day(),
            day.year()
        ),
    }
}

pub(super) fn device_time(seconds: u64) -> String {
    let Some(time) = i64::try_from(seconds)
        .ok()
        .and_then(|seconds| time::OffsetDateTime::from_unix_timestamp(seconds).ok())
    else {
        return String::new();
    };
    let local = time::UtcOffset::current_local_offset().unwrap_or(time::UtcOffset::UTC);
    let time = time.to_offset(local);
    format!("{} {:02}:{:02}", time.date(), time.hour(), time.minute())
}

/// How often a task runs, in words.
pub(super) fn describe(repeat: &Repeat) -> String {
    let (hour, minute) = repeat.time();
    let time = time_text(hour, minute);
    match repeat {
        Repeat::Once { at } => crate::locale::phrase("Once on {} at {}", &[&date_text(*at), &time]),
        Repeat::Daily { .. } => crate::locale::phrase("Every day at {}", &[&time]),
        Repeat::Weekdays { .. } => crate::locale::phrase("Weekdays at {}", &[&time]),
        Repeat::Weekly { days, .. } => {
            let names: Vec<&str> = Weekday::ALL
                .into_iter()
                .filter(|day| days & (1 << day.index()) != 0)
                .map(day_name)
                .collect();
            crate::locale::phrase("{} at {}", &[&names.join(", "), &time])
        }
    }
}

fn day_name(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => t("Mon"),
        Weekday::Tuesday => t("Tue"),
        Weekday::Wednesday => t("Wed"),
        Weekday::Thursday => t("Thu"),
        Weekday::Friday => t("Fri"),
        Weekday::Saturday => t("Sat"),
        Weekday::Sunday => t("Sun"),
    }
}

#[cfg(test)]
mod tests {
    use time::{Date, Month, UtcOffset};

    use super::*;

    fn moment(day: (i32, u8, u8), hour: u8, offset: i8) -> OffsetDateTime {
        Date::from_calendar_date(day.0, Month::try_from(day.1).unwrap(), day.2)
            .unwrap()
            .with_hms(hour, 0, 0)
            .unwrap()
            .assume_offset(UtcOffset::from_hms(offset, 0, 0).unwrap())
    }

    #[test]
    fn a_day_is_headed_by_how_long_ago_it_was_and_then_by_its_date() {
        let now = moment((2026, 12, 4), 10, 9);
        let at = |moment: OffsetDateTime| Some(moment.unix_timestamp() as u64);
        let head = |at| heading(at, now);
        assert_eq!(head(at(moment((2026, 12, 4), 9, 9))), "Today");
        // 23:00 UTC on Dec 3 is 08:00 on Dec 4 at UTC+9: still today.
        assert_eq!(head(at(moment((2026, 12, 3), 23, 0))), "Today");
        assert_eq!(head(at(moment((2026, 12, 3), 20, 9))), "Yesterday");
        assert_eq!(
            head(at(moment((2026, 11, 30), 12, 9))),
            "Monday, November 30"
        );
        assert_eq!(
            head(at(moment((2025, 7, 1), 12, 9))),
            "Tuesday, July 1, 2025"
        );
        assert_eq!(head(None), "Earlier");
    }
}
