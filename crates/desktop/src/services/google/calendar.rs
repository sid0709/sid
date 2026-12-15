//! The events of the next hours of a Google account's primary calendar, for the Full Agent's Today rail
//! (docs/full-agent-harness.md §4.6): what each is called, when it starts and ends, and where. Nothing else of an
//! event is asked for.

use serde_json::Value;
use sid_harness::mission::agenda::Event;
use time::{
    Date, Duration, Month, OffsetDateTime, PrimitiveDateTime, Time, UtcOffset,
    format_description::well_known::Rfc3339,
};

use super::{Account, CALENDAR, http};

/// The most events one read gives: far more than two days hold.
const EVENTS: usize = 100;

/// What a read of the calendar gave.
pub(crate) struct Upcoming {
    pub(crate) events: Vec<Event>,
    /// Whether the account's access was renewed for the read, so that it is kept.
    pub(crate) renewed: bool,
}

impl Account {
    /// The events that end after now and begin within `hours`; none of an account that did not grant its calendar.
    /// `offset` is the local clock's: an event of whole days begins at the local midnight of its date.
    pub(crate) fn upcoming_events(
        &mut self,
        hours: i64,
        offset: UtcOffset,
    ) -> Result<Option<Upcoming>, String> {
        if !self.has_scope(CALENDAR) {
            return Ok(None);
        }
        let expires = self.tokens.expires;
        self.renew()?;
        let now = OffsetDateTime::now_utc();
        let text = |at: OffsetDateTime| {
            at.format(&Rfc3339)
                .map_err(|_| "Could not format the current date.".to_owned())
        };
        let mut url =
            url::Url::parse("https://www.googleapis.com/calendar/v3/calendars/primary/events")
                .map_err(|_| "Google Calendar's address is invalid.")?;
        url.query_pairs_mut().extend_pairs([
            ("maxResults", EVENTS.to_string().as_str()),
            // Google bounds an event's end by `timeMin`, so an event that goes on now is read.
            ("timeMin", &text(now)?),
            ("timeMax", &text(now + Duration::hours(hours))?),
            ("singleEvents", "true"),
            ("orderBy", "startTime"),
            ("fields", "items(id,status,summary,location,start,end)"),
        ]);
        let calendar = http::get_json(url.as_str(), &self.tokens.access)?;
        Ok(Some(Upcoming {
            events: events(&calendar, offset),
            renewed: self.tokens.expires != expires,
        }))
    }
}

/// The events of a calendar's answer. One that was cancelled, or whose times cannot be read, is left out.
fn events(calendar: &Value, offset: UtcOffset) -> Vec<Event> {
    calendar["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| item["status"].as_str() != Some("cancelled"))
        .filter_map(|item| {
            let (starts_ms, all_day) = moment(&item["start"], offset)?;
            let (ends_ms, _) = moment(&item["end"], offset)?;
            let title = item["summary"]
                .as_str()
                .filter(|title| !title.trim().is_empty())
                .unwrap_or("(No title)");
            Some(Event {
                id: item["id"].as_str()?.to_owned(),
                title: title.to_owned(),
                starts_ms,
                ends_ms,
                all_day,
                place: item["location"].as_str().unwrap_or_default().to_owned(),
            })
        })
        .collect()
}

/// When an event starts or ends, in milliseconds since 1970, and whether it is of whole days: such an event has a
/// date, which begins at the local midnight.
fn moment(at: &Value, offset: UtcOffset) -> Option<(u64, bool)> {
    if let Some(text) = at["dateTime"].as_str() {
        return Some((ms(OffsetDateTime::parse(text, &Rfc3339).ok()?)?, false));
    }
    let mut parts = at["date"].as_str()?.splitn(3, '-');
    let year: i32 = parts.next()?.parse().ok()?;
    let month = Month::try_from(parts.next()?.parse::<u8>().ok()?).ok()?;
    let day: u8 = parts.next()?.parse().ok()?;
    let date = Date::from_calendar_date(year, month, day).ok()?;
    let midnight = PrimitiveDateTime::new(date, Time::MIDNIGHT).assume_offset(offset);
    Some((ms(midnight)?, true))
}

fn ms(at: OffsetDateTime) -> Option<u64> {
    u64::try_from(at.unix_timestamp_nanos() / 1_000_000).ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use time::UtcOffset;

    use super::events;

    #[test]
    fn an_answer_gives_its_events_with_their_times_and_whole_days_at_local_midnight() {
        let seoul = UtcOffset::from_hms(9, 0, 0).unwrap();
        let calendar = json!({ "items": [
            {
                "id": "a",
                "summary": "Design review",
                "location": "Room 2",
                "start": { "dateTime": "2026-12-15T15:00:00+09:00" },
                "end": { "dateTime": "2026-12-15T16:00:00+09:00" },
            },
            {
                "id": "b",
                "summary": "Mom's birthday",
                "start": { "date": "2026-12-16" },
                "end": { "date": "2026-12-17" },
            },
            { "id": "c", "status": "cancelled", "summary": "Gone",
              "start": { "dateTime": "2026-12-15T11:00:00Z" }, "end": { "dateTime": "2026-12-15T12:00:00Z" } },
            { "id": "d", "start": { "dateTime": "2026-12-15T11:00:00Z" }, "end": { "dateTime": "2026-12-15T12:00:00Z" } },
            { "id": "e", "summary": "No times" },
        ]});

        let events = events(&calendar, seoul);

        let ids: Vec<&str> = events.iter().map(|event| event.id.as_str()).collect();
        assert_eq!(ids, ["a", "b", "d"]);
        // 15:00 in Seoul is 06:00 UTC.
        assert_eq!(events[0].starts_ms, 1_797_314_400_000);
        assert_eq!(events[0].ends_ms - events[0].starts_ms, 60 * 60 * 1000);
        assert_eq!(
            (events[0].place.as_str(), events[0].all_day),
            ("Room 2", false)
        );
        // The 16th begins at midnight in Seoul: 15:00 UTC on the 15th.
        assert_eq!(events[1].starts_ms, 1_797_346_800_000);
        assert!(events[1].all_day);
        assert_eq!(events[2].title, "(No title)");
    }
}
