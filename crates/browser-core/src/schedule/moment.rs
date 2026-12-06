//! A wall-clock minute, as a person reads it off a clock: year, month, day, hour and minute, with
//! no zone. Scheduled tasks are set in local time ("every morning at 8:30"), so the scheduler works
//! in this type and is handed the current moment by its caller. That keeps the maths free of the
//! system clock (tests hand it any moment) and free of time-zone rules (a skipped hour on a
//! daylight-saving change fires late and a repeated hour is guarded by the last moment handled,
//! see `due`).

use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

/// A day of the week, Monday first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    pub const ALL: [Self; 7] = [
        Self::Monday,
        Self::Tuesday,
        Self::Wednesday,
        Self::Thursday,
        Self::Friday,
        Self::Saturday,
        Self::Sunday,
    ];

    /// The day's place in the week, Monday 0.
    pub fn index(self) -> u8 {
        self as u8
    }

    /// The day with this place in the week.
    pub fn from_index(index: u8) -> Option<Self> {
        Self::ALL.get(usize::from(index)).copied()
    }

    /// The day's short English key, as pages and forms name it.
    pub fn key(self) -> &'static str {
        ["mon", "tue", "wed", "thu", "fri", "sat", "sun"][usize::from(self.index())]
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|day| day.key() == key)
    }
}

/// A minute of local time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Moment {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
}

impl Default for Moment {
    /// The start of 1970, before any moment a task can have.
    fn default() -> Self {
        Self {
            year: 1970,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
        }
    }
}

impl Moment {
    /// A moment, or none when the date or the time of day does not exist.
    pub fn new(year: i32, month: u8, day: u8, hour: u8, minute: u8) -> Option<Self> {
        let valid = (1..=12).contains(&month)
            && (1..=days_in_month(year, month)).contains(&day)
            && hour < 24
            && minute < 60
            && (1970..=9999).contains(&year);
        valid.then_some(Self {
            year,
            month,
            day,
            hour,
            minute,
        })
    }

    /// The moment a count of seconds since 1970 (UTC) is, on a clock `offset` seconds ahead of UTC.
    pub fn from_unix(seconds: i64, offset: i32) -> Option<Self> {
        let local = seconds.checked_add(i64::from(offset))?;
        let days = local.div_euclid(86_400);
        let rest = local.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        Self::new(
            i32::try_from(year).ok()?,
            month,
            day,
            u8::try_from(rest / 3_600).ok()?,
            u8::try_from(rest % 3_600 / 60).ok()?,
        )
    }

    /// Days since 1970-01-01 of this moment's date.
    fn days(self) -> i64 {
        days_from_civil(i64::from(self.year), self.month, self.day)
    }

    /// Minutes since 1970-01-01 00:00 on this clock.
    pub fn minutes(self) -> i64 {
        self.days() * 1_440 + i64::from(self.hour) * 60 + i64::from(self.minute)
    }

    pub fn weekday(self) -> Weekday {
        // 1970-01-01 was a Thursday.
        let index = (self.days() + 3).rem_euclid(7);
        Weekday::ALL[usize::try_from(index).unwrap_or(0)]
    }

    /// The same time of day, this many days later (or earlier). None past the years that are kept.
    pub fn add_days(self, days: i64) -> Option<Self> {
        let (year, month, day) = civil_from_days(self.days().checked_add(days)?);
        Self::new(
            i32::try_from(year).ok()?,
            month,
            day,
            self.hour,
            self.minute,
        )
    }

    /// The same date at another time of day.
    pub fn at(self, hour: u8, minute: u8) -> Option<Self> {
        Self::new(self.year, self.month, self.day, hour, minute)
    }

    /// Whole minutes from `earlier` to this moment; negative when `earlier` is later.
    pub fn minutes_since(self, earlier: Self) -> i64 {
        self.minutes() - earlier.minutes()
    }
}

impl fmt::Display for Moment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:04}-{:02}-{:02} {:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute
        )
    }
}

impl FromStr for Moment {
    type Err = ();

    /// `2026-12-06 08:30`, or with a `T` between the date and the time.
    fn from_str(text: &str) -> Result<Self, ()> {
        let (date, time) = text.trim().split_once([' ', 'T']).ok_or(())?;
        let mut date = date.split('-');
        let mut time = time.split(':');
        let number = |part: Option<&str>| part.and_then(|part| part.parse::<i32>().ok());
        let year = number(date.next()).ok_or(())?;
        let month = number(date.next()).ok_or(())?;
        let day = number(date.next()).ok_or(())?;
        let hour = number(time.next()).ok_or(())?;
        let minute = number(time.next()).ok_or(())?;
        if date.next().is_some() || time.next().is_some() {
            return Err(());
        }
        Self::new(
            year,
            u8::try_from(month).map_err(|_| ())?,
            u8::try_from(day).map_err(|_| ())?,
            u8::try_from(hour).map_err(|_| ())?,
            u8::try_from(minute).map_err(|_| ())?,
        )
        .ok_or(())
    }
}

impl Serialize for Moment {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Moment {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse()
            .map_err(|()| serde::de::Error::custom(format!("not a moment: {text:?}")))
    }
}

pub fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

pub fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Days since 1970-01-01 of a date of the proleptic Gregorian calendar (Howard Hinnant's
/// algorithm).
fn days_from_civil(year: i64, month: u8, day: u8) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month = i64::from(month);
    let shifted = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * shifted + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The date of a count of days since 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = u8::try_from(day_of_year - (153 * shifted + 2) / 5 + 1).unwrap_or(1);
    let month = u8::try_from(if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    })
    .unwrap_or(1);
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i32, month: u8, day: u8, hour: u8, minute: u8) -> Moment {
        Moment::new(year, month, day, hour, minute).unwrap()
    }

    #[test]
    fn dates_that_do_not_exist_are_refused() {
        assert!(Moment::new(2026, 2, 29, 0, 0).is_none());
        assert!(Moment::new(2028, 2, 29, 0, 0).is_some());
        assert!(Moment::new(2026, 13, 1, 0, 0).is_none());
        assert!(Moment::new(2026, 4, 31, 0, 0).is_none());
        assert!(Moment::new(2026, 4, 30, 24, 0).is_none());
        assert!(Moment::new(2026, 4, 30, 23, 60).is_none());
        assert!(Moment::new(1969, 12, 31, 0, 0).is_none());
    }

    #[test]
    fn days_of_the_week_and_the_calendar_agree_with_known_dates() {
        assert_eq!(at(1970, 1, 1, 0, 0).weekday(), Weekday::Thursday);
        assert_eq!(at(2026, 12, 6, 8, 0).weekday(), Weekday::Sunday);
        assert_eq!(at(2024, 2, 29, 0, 0).weekday(), Weekday::Thursday);
        assert_eq!(at(2000, 3, 1, 0, 0).weekday(), Weekday::Wednesday);
        assert_eq!(at(2026, 12, 6, 0, 0).minutes() % 1_440, 0);
    }

    #[test]
    fn days_are_added_across_months_years_and_leap_days() {
        assert_eq!(
            at(2026, 12, 31, 8, 30).add_days(1),
            Some(at(2027, 1, 1, 8, 30))
        );
        assert_eq!(
            at(2028, 2, 28, 8, 30).add_days(1),
            Some(at(2028, 2, 29, 8, 30))
        );
        assert_eq!(
            at(2027, 2, 28, 8, 30).add_days(1),
            Some(at(2027, 3, 1, 8, 30))
        );
        assert_eq!(
            at(2026, 3, 1, 0, 0).add_days(-1),
            Some(at(2026, 2, 28, 0, 0))
        );
        assert_eq!(
            at(2026, 1, 1, 0, 0).add_days(365),
            Some(at(2027, 1, 1, 0, 0))
        );
    }

    #[test]
    fn unix_seconds_become_a_local_moment() {
        // 2026-12-06 00:00:00 UTC.
        let seconds = 1_796_515_200;
        assert_eq!(Moment::from_unix(seconds, 0), Some(at(2026, 12, 6, 0, 0)));
        // Seoul is nine hours ahead.
        assert_eq!(
            Moment::from_unix(seconds + 90, 9 * 3_600),
            Some(at(2026, 12, 6, 9, 1))
        );
        // New York, five hours behind: the evening of the day before.
        assert_eq!(
            Moment::from_unix(seconds, -5 * 3_600),
            Some(at(2026, 12, 5, 19, 0))
        );
    }

    #[test]
    fn minutes_between_moments_count_across_days() {
        let a = at(2026, 12, 5, 23, 50);
        let b = at(2026, 12, 6, 0, 10);
        assert_eq!(b.minutes_since(a), 20);
        assert_eq!(a.minutes_since(b), -20);
        assert!(a < b);
    }

    #[test]
    fn a_moment_is_kept_as_readable_text() {
        let moment = at(2026, 12, 6, 8, 5);
        let text = serde_json::to_string(&moment).unwrap();
        assert_eq!(text, "\"2026-12-06 08:05\"");
        assert_eq!(serde_json::from_str::<Moment>(&text).unwrap(), moment);
        assert_eq!("2026-12-06T08:05".parse::<Moment>(), Ok(moment));
        for bad in ["", "2026-12-06", "2026-13-06 08:05", "2026-12-06 8", "x y"] {
            assert!(bad.parse::<Moment>().is_err(), "{bad:?}");
        }
        assert!(serde_json::from_str::<Moment>("\"never\"").is_err());
    }

    #[test]
    fn weekday_keys_round_trip() {
        for day in Weekday::ALL {
            assert_eq!(Weekday::from_key(day.key()), Some(day));
            assert_eq!(Weekday::from_index(day.index()), Some(day));
        }
        assert_eq!(Weekday::from_key("someday"), None);
        assert_eq!(Weekday::from_index(7), None);
    }
}
