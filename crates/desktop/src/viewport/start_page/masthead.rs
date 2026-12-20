//! The top of the start page, as the canvas draws it: the date in small capitals, a big thin clock
//! and the greeting under it, all in the middle. Without the clock the greeting grows and thins.

use gpui::{AnyElement, App, FontWeight, SharedString, div, prelude::*, px};
use time::{OffsetDateTime, Weekday};

use super::{Look, opening};
use crate::{
    locale::{is_korean, phrase, t},
    window::BrowserWindow,
};

pub(super) fn render(
    browser: &BrowserWindow,
    look: Look,
    motion: Option<opening::Motion>,
    take: usize,
    cx: &App,
) -> Option<AnyElement> {
    let clock = browser.profile.start_clock;
    let greets = browser.profile.start_greeting;
    if !(clock || greets) {
        return None;
    }
    let now = browser.clock;
    let name = browser
        .kind
        .source_id()
        .and_then(|id| crate::app::directory(cx).get(id))
        .and_then(|profile| profile.name.split_whitespace().next().map(str::to_owned));
    let greeting = SharedString::from(sentence(greeting_for(now.hour(), name.as_deref())));
    let hero = div()
        .flex()
        .flex_col()
        .items_center()
        .text_center()
        .when(greets, |hero| {
            hero.child(
                div()
                    .text_size(px(12.))
                    .line_height(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(look.tk.ink_secondary)
                    .child(SharedString::from(date_label(now))),
            )
        })
        .when(clock, |hero| {
            hero.child(
                div()
                    .mt(px(8.))
                    .text_size(px(112.))
                    .line_height(px(108.))
                    .font_weight(FontWeight::LIGHT)
                    .text_color(look.tk.ink)
                    .child(SharedString::from(time_label(now))),
            )
        })
        .when(greets, |hero| {
            hero.child(
                div()
                    .mt(px(10.))
                    .text_size(px(if clock { 30. } else { 52. }))
                    .line_height(px(if clock { 38. } else { 60. }))
                    .font_weight(if clock {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::LIGHT
                    })
                    .text_color(look.greet)
                    .child(greeting),
            )
        });
    Some(opening::rise(hero, motion, take, 0))
}

/// The time on a twelve-hour clock, as the canvas shows it: `11:20`, the greeting saying which half
/// of the day it is.
fn time_label(now: OffsetDateTime) -> String {
    let hour = now.hour() % 12;
    format!("{}:{:02}", if hour == 0 { 12 } else { hour }, now.minute())
}

/// The greeting for the hour, said to the profile's first name when it has one.
fn greeting_for(hour: u8, name: Option<&str>) -> String {
    match (hour, name) {
        (5..12, None) => t("Good morning").to_owned(),
        (5..12, Some(name)) => phrase("Good morning, {}", &[&name]),
        (12..18, None) => t("Good afternoon").to_owned(),
        (12..18, Some(name)) => phrase("Good afternoon, {}", &[&name]),
        (_, None) => t("Good evening").to_owned(),
        (_, Some(name)) => phrase("Good evening, {}", &[&name]),
    }
}

/// The greeting as the canvas writes it, a sentence with its full stop; Korean's own greeting ends
/// as it is.
fn sentence(greeting: String) -> String {
    if is_korean() {
        greeting
    } else {
        greeting + "."
    }
}

/// The date over the clock: `THURSDAY, DECEMBER 17`, and in Korean `12월 17일 목요일`.
fn date_label(now: OffsetDateTime) -> String {
    if is_korean() {
        // The month's number, the day and the weekday; the English template only names the
        // Korean one.
        let weekday = match now.weekday() {
            Weekday::Monday => t("Monday"),
            Weekday::Tuesday => t("Tuesday"),
            Weekday::Wednesday => t("Wednesday"),
            Weekday::Thursday => t("Thursday"),
            Weekday::Friday => t("Friday"),
            Weekday::Saturday => t("Saturday"),
            Weekday::Sunday => t("Sunday"),
        };
        return phrase(
            "{0}/{1} {2}",
            &[&u8::from(now.month()), &now.day(), &weekday],
        );
    }
    format!("{}, {} {}", now.weekday(), now.month(), now.day()).to_uppercase()
}

#[cfg(test)]
mod tests {
    use time::{Date, Month, OffsetDateTime};

    use super::{date_label, greeting_for, sentence, time_label};
    use crate::locale::testing::drawn_in;

    /// Dec `day`, 2026 (the 5th is a Saturday) at `hour`:30.
    fn at(day: u8, hour: u8) -> OffsetDateTime {
        Date::from_calendar_date(2026, Month::December, day)
            .unwrap()
            .with_hms(hour, 30, 0)
            .unwrap()
            .assume_utc()
    }

    #[test]
    fn english_dates_are_spelled_out_in_capitals_and_greetings_end_with_a_stop() {
        let (dates, missing) = drawn_in(false, || {
            (5..=11)
                .map(|day| date_label(at(day, 9)))
                .collect::<Vec<_>>()
        });
        assert_eq!(
            dates,
            [
                "SATURDAY, DECEMBER 5",
                "SUNDAY, DECEMBER 6",
                "MONDAY, DECEMBER 7",
                "TUESDAY, DECEMBER 8",
                "WEDNESDAY, DECEMBER 9",
                "THURSDAY, DECEMBER 10",
                "FRIDAY, DECEMBER 11"
            ]
        );
        assert!(missing.is_empty());
        for hour in 0..24 {
            let hello = match hour {
                5..12 => "Good morning",
                12..18 => "Good afternoon",
                _ => "Good evening",
            };
            let (said, _) = drawn_in(false, || {
                (
                    sentence(greeting_for(hour, None)),
                    sentence(greeting_for(hour, Some("Robin"))),
                )
            });
            assert_eq!(said, (format!("{hello}."), format!("{hello}, Robin.")));
        }
    }

    #[test]
    fn the_clock_reads_twelve_hours_without_a_marker() {
        let time = |hour: u8, minute: u8| {
            time_label(
                at(5, 0)
                    .replace_hour(hour)
                    .unwrap()
                    .replace_minute(minute)
                    .unwrap(),
            )
        };
        assert_eq!(time(11, 20), "11:20");
        assert_eq!(time(0, 5), "12:05");
        assert_eq!(time(12, 0), "12:00");
        assert_eq!(time(23, 59), "11:59");
    }

    #[test]
    fn korean_greetings_and_dates_have_their_words() {
        let (said, missing) = drawn_in(true, || {
            let dates: Vec<_> = (5..=11).map(|day| date_label(at(day, 9))).collect();
            let hello = [4, 9, 15, 21].map(|hour| {
                (
                    sentence(greeting_for(hour, None)),
                    sentence(greeting_for(hour, Some("Robin"))),
                )
            });
            (dates, hello)
        });
        assert!(missing.is_empty(), "no Korean for {missing:?}");
        let (dates, hello) = said;
        assert_eq!(
            dates,
            [
                "12월 5일 토요일",
                "12월 6일 일요일",
                "12월 7일 월요일",
                "12월 8일 화요일",
                "12월 9일 수요일",
                "12월 10일 목요일",
                "12월 11일 금요일"
            ]
        );
        let hello: Vec<_> = hello
            .iter()
            .map(|(plain, named)| (plain.as_str(), named.as_str()))
            .collect();
        assert_eq!(
            hello,
            [
                ("좋은 저녁입니다", "Robin님, 좋은 저녁입니다"),
                ("좋은 아침입니다", "Robin님, 좋은 아침입니다"),
                ("좋은 오후입니다", "Robin님, 좋은 오후입니다"),
                ("좋은 저녁입니다", "Robin님, 좋은 저녁입니다"),
            ]
        );
    }
}
