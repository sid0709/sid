//! The history page's pages by the day they were visited, newest first: Today, Yesterday, then
//! the date. Pages without a time (imported ones) come last, under Earlier.

use browser_core::InternalUrl;
use time::OffsetDateTime;

use super::{controls::*, esc};
use crate::{locale::t, pages::snapshot::Visit};

/// The history page's list: a search field and one card a day.
pub(super) fn render(url: &InternalUrl, visits: &[Visit]) -> String {
    if visits.is_empty() {
        return card(&row("History is empty", "", ""));
    }
    let query = url::form_urlencoded::parse(url.query.as_bytes())
        .find(|(key, _)| key == "q")
        .map(|(_, value)| value)
        .unwrap_or_default();
    let label = esc(t("Search history"));
    let filter = format!(
        r#"<input class="field" type="search" placeholder="{label}" aria-label="{label}" value="{}" data-library-filter>"#,
        esc(&query)
    );
    let folded = query.trim().to_lowercase();
    let now = crate::window::local_now();
    let mut any = false;
    let mut days = String::new();
    for (day, entries) in by_day(visits, now) {
        let mut shown = false;
        let rows: String = entries
            .iter()
            .filter_map(|visit| {
                let address = browser_core::navigation_address(&visit.address)?;
                let title = if visit.title.is_empty() {
                    &address
                } else {
                    &visit.title
                };
                let matched = format!("{} {}", title.to_lowercase(), address.to_lowercase())
                    .contains(&folded);
                shown |= matched;
                let hidden = if matched { "" } else { " hidden" };
                Some(format!(
                    r#"<a class="row row-link" href="{}" data-library-entry{hidden}>{}<span class="link-arrow">{}</span></a>"#,
                    esc(&address),
                    description(title, &address),
                    icon("chevron-right", 14),
                ))
            })
            .collect();
        any |= shown;
        let hidden = if shown { "" } else { " hidden" };
        days.push_str(&format!(
            r#"<div data-library-group{hidden}><div class="section-head"><h2>{}</h2></div><div class="card">{rows}</div></div>"#,
            esc(&day)
        ));
    }
    let none = if any { " hidden" } else { "" };
    format!(
        r#"<section class="section">{filter}<div id="results">{days}<div class="card" data-library-empty{none}><p class="row">{}</p></div></div></section>"#,
        esc(t("No matching pages."))
    )
}

/// The visits in runs of the same day, each with its heading.
fn by_day(visits: &[Visit], now: OffsetDateTime) -> Vec<(String, Vec<&Visit>)> {
    let mut days: Vec<(String, Vec<&Visit>)> = Vec::new();
    for visit in visits {
        let day = heading(visit.at, now);
        match days.last_mut() {
            Some((last, entries)) if *last == day => entries.push(visit),
            _ => days.push((day, vec![visit])),
        }
    }
    days
}

pub(crate) fn heading(at: Option<u64>, now: OffsetDateTime) -> String {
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

#[cfg(test)]
mod tests {
    use time::{Date, Month, UtcOffset};

    use super::*;

    fn visit(url: &str, at: Option<u64>) -> Visit {
        Visit {
            title: String::new(),
            address: url.into(),
            at,
        }
    }

    fn moment(day: (i32, u8, u8), hour: u8, offset: i8) -> OffsetDateTime {
        Date::from_calendar_date(day.0, Month::try_from(day.1).unwrap(), day.2)
            .unwrap()
            .with_hms(hour, 0, 0)
            .unwrap()
            .assume_offset(UtcOffset::from_hms(offset, 0, 0).unwrap())
    }

    #[test]
    fn visits_are_grouped_by_local_day() {
        let now = moment((2026, 12, 4), 10, 9);
        let at = |moment: OffsetDateTime| Some(moment.unix_timestamp() as u64);
        let visits = [
            visit("https://a.example/", at(moment((2026, 12, 4), 9, 9))),
            // 23:00 UTC on Dec 3 is 08:00 on Dec 4 at UTC+9: still today.
            visit("https://b.example/", at(moment((2026, 12, 3), 23, 0))),
            visit("https://c.example/", at(moment((2026, 12, 3), 20, 9))),
            visit("https://d.example/", at(moment((2026, 11, 30), 12, 9))),
            visit("https://e.example/", at(moment((2025, 7, 1), 12, 9))),
            visit("https://f.example/", None),
        ];
        let days: Vec<(String, usize)> = by_day(&visits, now)
            .into_iter()
            .map(|(day, entries)| (day, entries.len()))
            .collect();
        assert_eq!(
            days,
            [
                ("Today".to_owned(), 2),
                ("Yesterday".to_owned(), 1),
                ("Monday, November 30".to_owned(), 1),
                ("Tuesday, July 1, 2025".to_owned(), 1),
                ("Earlier".to_owned(), 1),
            ]
        );
    }
}
