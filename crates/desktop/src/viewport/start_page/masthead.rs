use std::{f32::consts::PI, time::Duration};

use gpui::{
    Animation, AnimationExt as _, App, Div, FontWeight, SharedString, Transformation, div,
    prelude::*, px, radians, rgb, size,
};
use time::{OffsetDateTime, Weekday};

use crate::{
    chrome::shadow,
    locale::{is_korean, phrase, t},
    window::BrowserWindow,
};

use super::StartPalette;

pub(super) fn render(
    browser: &BrowserWindow,
    width: f32,
    height: f32,
    palette: StartPalette,
    cx: &App,
) -> Div {
    let now = browser.clock;
    let hour = now.hour();
    let greeting = SharedString::from(greeting_for(
        hour,
        browser
            .kind
            .source_id()
            .and_then(|id| crate::app::directory(cx).get(id))
            .map(|profile| profile.name.as_str()),
    ));
    let time = format!(
        "{}:{:02}",
        if hour.is_multiple_of(12) {
            12
        } else {
            hour % 12
        },
        now.minute()
    );
    let date = date_label(now);
    let gutter = if width < 480. { 24. } else { 40. };
    div()
        .absolute()
        .top(px((height * 0.06).clamp(20., 64.)))
        .left(px(gutter))
        .right(px(gutter))
        .flex()
        .items_start()
        .justify_between()
        .gap(px(12.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::BOLD)
                .line_height(px(43.))
                .text_size(px((height * 0.038).clamp(24., 38.).min(width * 0.085)))
                .when(browser.profile.start_greeting, |label| {
                    label.child(greeting)
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(6.))
                .flex_none()
                .when(browser.profile.start_clock, |column| {
                    column.child(
                        div()
                            .flex()
                            // Korean says 오전/오후 before the time, not after it.
                            .when(is_korean(), |row| row.flex_row_reverse())
                            .items_end()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px((height * 0.042).clamp(28., 42.)))
                                    .line_height(px((height * 0.042).clamp(28., 42.)))
                                    .font_weight(FontWeight::LIGHT)
                                    .child(SharedString::from(time)),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(rgb(palette.muted))
                                    .pb(px(3.))
                                    .child(if hour < 12 { t("AM") } else { t("PM") }),
                            ),
                    )
                })
                .when(browser.profile.start_greeting, |column| {
                    column.child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(palette.muted))
                            .child(SharedString::from(date)),
                    )
                }),
        )
}

/// The greeting for the hour, said to the profile's name when it has one.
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

/// The date under the clock: `SAT · DEC 5`, and in Korean `12월 5일 토요일`.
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
    format!(
        "{} · {} {}",
        &now.weekday().to_string()[..3],
        &now.month().to_string()[..3],
        now.day()
    )
    .to_uppercase()
}

pub(super) fn mark(
    height: f32,
    color: u32,
    window_height: f32,
    spin: usize,
    focused: bool,
    motion: browser_core::StartMotion,
) -> impl IntoElement {
    let width = height * 0.8256;
    div()
        .relative()
        .w(px(width))
        .h(px(height))
        .flex_none()
        .mt(px(if window_height < 600. { 8. } else { 42. }))
        .mb(px(if window_height < 600. { 20. } else { 46. }))
        .when(focused, |mark| {
            mark.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded_full()
                    .shadow(vec![shadow(0., height * 0.5, (color << 8) | 0x43)]),
            )
        })
        .children(mark_layers(width, height, color, spin, motion))
}

fn mark_layers(
    width: f32,
    height: f32,
    color: u32,
    spin: usize,
    motion: browser_core::StartMotion,
) -> [gpui::AnyElement; 2] {
    use browser_core::StartMotion;

    let motion = if crate::chrome::motion::reduced() {
        StartMotion::Still
    } else {
        motion
    };

    let glow = gpui::svg()
        .path("sid-glow.svg")
        .absolute()
        .left(px(-height * 0.32))
        .top(px(-height * 0.32))
        .w(px(width + height * 0.64))
        .h(px(height * 1.64))
        .text_color(rgb(color));
    let logo = gpui::svg()
        .path("sid-mark")
        .w(px(width))
        .h(px(height))
        .text_color(rgb(color));
    let (duration, rotation) = match motion {
        StartMotion::Cinematic => (900, PI),
        StartMotion::Quick => (280, 0.),
        StartMotion::Still => {
            return [
                glow.opacity(0.42).into_any_element(),
                logo.into_any_element(),
            ];
        }
    };
    let animation =
        || Animation::new(Duration::from_millis(duration)).with_easing(|t| 1. - (1. - t).powi(4));
    [
        glow.with_animation(("start-glow", spin), animation(), |glow, t| {
            glow.opacity(0.42 * t)
        })
        .into_any_element(),
        logo.with_animation(("start-mark", spin), animation(), move |logo, t| {
            logo.opacity(t).with_transformation(
                Transformation::rotate(radians(-rotation * (1. - t)))
                    .with_scaling(size(0.55 + 0.45 * t, 0.55 + 0.45 * t)),
            )
        })
        .into_any_element(),
    ]
}

#[cfg(test)]
mod tests {
    use time::{Date, Month, OffsetDateTime};

    use super::{date_label, greeting_for};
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
    fn english_greetings_and_dates_read_as_before() {
        let (dates, missing) = drawn_in(false, || {
            (5..=11)
                .map(|day| date_label(at(day, 9)))
                .collect::<Vec<_>>()
        });
        assert_eq!(
            dates,
            [
                "SAT · DEC 5",
                "SUN · DEC 6",
                "MON · DEC 7",
                "TUE · DEC 8",
                "WED · DEC 9",
                "THU · DEC 10",
                "FRI · DEC 11"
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
                (greeting_for(hour, None), greeting_for(hour, Some("Robin")))
            });
            assert_eq!(said, (hello.to_owned(), format!("{hello}, Robin")));
        }
    }

    #[test]
    fn korean_greetings_and_dates_have_their_words() {
        let (said, missing) = drawn_in(true, || {
            let dates: Vec<_> = (5..=11).map(|day| date_label(at(day, 9))).collect();
            let hello = [4, 9, 15, 21]
                .map(|hour| (greeting_for(hour, None), greeting_for(hour, Some("Robin"))));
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

    #[test]
    fn the_clock_marker_has_its_korean() {
        let (said, missing) = drawn_in(true, || [crate::locale::t("AM"), crate::locale::t("PM")]);
        assert!(missing.is_empty(), "no Korean for {missing:?}");
        assert_eq!(said, ["오전", "오후"]);
    }
}
