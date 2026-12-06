//! A moment in words, relative to now, as the Mac writes it: "now", "5 minutes ago",
//! "yesterday", "last week".

use std::time::SystemTime;

use time::{Date, Duration};

pub(crate) fn ago(then: SystemTime) -> String {
    let seconds = then.elapsed().map_or(0., |since| since.as_secs_f64());
    let now = crate::window::local_now();
    let then = now
        .checked_sub(Duration::seconds_f64(seconds))
        .unwrap_or(now);
    words(seconds, then.date(), now.date())
}

/// `seconds` have passed since a moment of the day `then`; it is `today`. Within a day the
/// time passed is rounded; beyond, days, weeks, months and years are counted on the
/// calendar.
fn words(seconds: f64, then: Date, today: Date) -> String {
    if seconds < 1. {
        return crate::locale::t("now").into();
    }
    if seconds < 60. {
        return count(seconds as i64, "second");
    }
    let minutes = (seconds / 60.).round() as i64;
    if minutes < 60 {
        return count(minutes, "minute");
    }
    let hours = (seconds / 3_600.).round() as i64;
    if hours < 24 {
        return count(hours, "hour");
    }
    let days = i64::from(today.to_julian_day() - then.to_julian_day());
    if days <= 1 {
        return crate::locale::t("yesterday").into();
    }
    if days < 7 {
        return count(days, "day");
    }
    let month = |date: Date| i64::from(date.year()) * 12 + i64::from(u8::from(date.month()));
    let months = month(today) - month(then);
    if days < 28 || months == 0 {
        // Weeks begin on Sunday.
        let week = |date: Date| i64::from((date.to_julian_day() + 1).div_euclid(7));
        return last_or(week(today) - week(then), "week");
    }
    if months < 12 {
        return last_or(months, "month");
    }
    last_or(i64::from(today.year() - then.year()), "year")
}

fn count(number: i64, unit: &str) -> String {
    let (one, many) = match unit {
        "second" => ("1 second ago", "{} seconds ago"),
        "minute" => ("1 minute ago", "{} minutes ago"),
        "hour" => ("1 hour ago", "{} hours ago"),
        "day" => ("1 day ago", "{} days ago"),
        "week" => ("1 week ago", "{} weeks ago"),
        "month" => ("1 month ago", "{} months ago"),
        _ => ("1 year ago", "{} years ago"),
    };
    if number == 1 {
        crate::locale::t(one).to_owned()
    } else {
        crate::locale::phrase(many, &[&number])
    }
}

fn last_or(number: i64, unit: &str) -> String {
    if number <= 1 {
        let last = match unit {
            "week" => "last week",
            "month" => "last month",
            _ => "last year",
        };
        crate::locale::t(last).to_owned()
    } else {
        count(number, unit)
    }
}

#[cfg(test)]
mod tests {
    use time::{Date, Duration, Month, PrimitiveDateTime, Time};

    use super::words;
    use crate::locale::testing::drawn_in;

    #[test]
    fn moments_read_as_the_mac_writes_them() {
        // What `Date.formatted(.relative(presentation: .named))` answered at this moment.
        let today = Date::from_calendar_date(2026, Month::December, 4).unwrap();
        let now = PrimitiveDateTime::new(today, Time::from_hms(10, 58, 43).unwrap());
        for (seconds, expected) in [
            (0., "now"),
            (1., "1 second ago"),
            (59., "59 seconds ago"),
            (89., "1 minute ago"),
            (90., "2 minutes ago"),
            (3_540., "59 minutes ago"),
            (3_570., "1 hour ago"),
            (5_400., "2 hours ago"),
            (84_599., "23 hours ago"),
            (84_600., "yesterday"),
            (108_000., "yesterday"),
            (129_599., "2 days ago"),
            (475_200., "6 days ago"),
            (561_600., "last week"),
            (1_000_000., "last week"),
            (1_555_200., "2 weeks ago"),
            (2_246_400., "3 weeks ago"),
            (2_300_000., "4 weeks ago"),
            (2_505_600., "last month"),
            (3_888_000., "2 months ago"),
            (28_944_000., "11 months ago"),
            (29_376_000., "last year"),
            (47_800_000., "last year"),
            (63_072_000., "2 years ago"),
        ] {
            let then = now - Duration::seconds_f64(seconds);
            assert_eq!(words(seconds, then.date(), today), expected, "{seconds}");
        }
    }

    #[test]
    fn every_moment_has_its_korean() {
        let today = Date::from_calendar_date(2026, Month::December, 4).unwrap();
        let (words_read, missing) = drawn_in(true, || {
            [
                0.,
                1.,
                59.,
                89.,
                90.,
                5_400.,
                84_600.,
                129_599.,
                475_200.,
                561_600.,
                1_555_200.,
                2_505_600.,
                3_888_000.,
                29_376_000.,
                63_072_000.,
            ]
            .map(|seconds| {
                let then = today - Duration::seconds_f64(seconds);
                words(seconds, then, today)
            })
        });
        assert!(missing.is_empty(), "{missing:?}");
        assert_eq!(words_read[1], "1초 전");
        assert_eq!(words_read[4], "2분 전");
        assert!(words_read.iter().all(|moment| !moment.contains("ago")));
    }
}
