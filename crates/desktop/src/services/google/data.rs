use serde_json::Value;

use super::{Account, CALENDAR, GMAIL, http};

/// The most messages and events one read gives: ceilings far above what an inbox or a calendar shows at a time, not sizes anyone
/// chose. The tools gave five messages and ten events, and a run that was asked for the meeting requests of a week was given the five
/// newest. When a ceiling is reached the read says so, before anything else.
const MESSAGES: usize = 500;
const EVENTS: usize = 2_500;
/// How many messages are read at the same time: each is a request of its own.
const WORKERS: usize = 8;

impl Account {
    pub(crate) fn recent(&mut self, service: &str) -> Result<String, String> {
        self.renew()?;
        match service {
            "gmail" if self.has_scope(GMAIL) => self.gmail(),
            "calendar" if self.has_scope(CALENDAR) => self.calendar(),
            _ => Err("This account did not grant access to that service.".into()),
        }
    }

    fn gmail(&self) -> Result<String, String> {
        let base = "https://gmail.googleapis.com/gmail/v1/users/me/messages";
        let list = http::get_json(
            &format!("{base}?maxResults={MESSAGES}&labelIds=INBOX"),
            &self.tokens.access,
        )?;
        let read = read_all(&message_ids(&list), WORKERS, |id| {
            http::get_json(
                &format!(
                    "{base}/{id}?format=metadata&metadataHeaders=Subject&metadataHeaders=From&metadataHeaders=Date"
                ),
                &self.tokens.access,
            )
            .map(|message| message_text(&message))
        });
        gmail_text(&list, read)
    }

    fn calendar(&self) -> Result<String, String> {
        let mut url =
            url::Url::parse("https://www.googleapis.com/calendar/v3/calendars/primary/events")
                .map_err(|_| "Google Calendar's address is invalid.")?;
        let now = time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .map_err(|_| "Could not format the current date.")?;
        url.query_pairs_mut().extend_pairs([
            ("maxResults", EVENTS.to_string().as_str()),
            ("timeMin", &now),
            ("singleEvents", "true"),
            ("orderBy", "startTime"),
            // Only what is read of an event: a calendar's events are many, and the rest of each is not told.
            ("fields", "nextPageToken,items(start,summary)"),
        ]);
        let calendar = http::get_json(url.as_str(), &self.tokens.access)?;
        Ok(calendar_text(&calendar))
    }
}

/// The IDs a message list holds, those that are what a message's ID is (hexadecimal): an ID is put in an address.
fn message_ids(list: &Value) -> Vec<String> {
    list["messages"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item["id"].as_str())
        .filter(|id| id.bytes().all(|c| c.is_ascii_hexdigit()))
        .map(str::to_owned)
        .collect()
}

/// Reads each of `ids` with `read`, by `workers` at a time, and gives the answers in the order of the IDs.
fn read_all<F>(ids: &[String], workers: usize, read: F) -> Vec<Result<String, String>>
where
    F: Fn(&str) -> Result<String, String> + Sync,
{
    if ids.is_empty() {
        return Vec::new();
    }
    let size = ids.len().div_ceil(workers.max(1));
    std::thread::scope(|scope| {
        let handles: Vec<_> = ids
            .chunks(size)
            .map(|chunk| {
                let read = &read;
                scope.spawn(move || chunk.iter().map(|id| read(id)).collect::<Vec<_>>())
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|_| vec![Err("A message could not be read.".into())])
            })
            .collect()
    })
}

/// One message as it is told: its subject, who it is from and when, and the start of what it says.
fn message_text(message: &Value) -> String {
    let header = |name: &str| {
        message["payload"]["headers"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|header| {
                header["name"]
                    .as_str()
                    .is_some_and(|key| key.eq_ignore_ascii_case(name))
            })
            .and_then(|header| header["value"].as_str())
            .unwrap_or("")
    };
    format!(
        "{}\n{} · {}\n{}",
        header("Subject"),
        header("From"),
        header("Date"),
        message["snippet"].as_str().unwrap_or("")
    )
}

/// The messages read, as the tool tells them. What says the read is partial comes first (more messages than the ceiling, or messages
/// that could not be read): the end of a long answer is what is cut by whoever takes it. A read in which no message could be read is
/// the error of the first.
fn gmail_text(list: &Value, read: Vec<Result<String, String>>) -> Result<String, String> {
    let asked = read.len();
    let failed: Vec<&String> = read.iter().filter_map(|read| read.as_ref().err()).collect();
    let messages: Vec<&str> = read
        .iter()
        .filter_map(|read| read.as_ref().ok())
        .map(String::as_str)
        .collect();
    if messages.is_empty() && !failed.is_empty() {
        return Err(failed[0].clone());
    }
    let mut text = String::new();
    if list["nextPageToken"].is_string() {
        text.push_str(&format!(
            "Only the {MESSAGES} newest inbox messages were read; there are more.\n\n"
        ));
    }
    if !failed.is_empty() {
        text.push_str(&format!(
            "{} of {asked} messages could not be read ({}).\n\n",
            failed.len(),
            failed[0]
        ));
    }
    if messages.is_empty() {
        return Ok("No recent messages.".into());
    }
    text.push_str(&messages.join("\n\n"));
    Ok(text)
}

/// The events of a calendar answer, as the tool tells them, with what says the read is partial first.
fn calendar_text(calendar: &Value) -> String {
    let events: Vec<String> = calendar["items"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|event| {
            let start = event["start"]["dateTime"]
                .as_str()
                .or_else(|| event["start"]["date"].as_str())
                .unwrap_or("");
            format!(
                "{start} · {}",
                event["summary"].as_str().unwrap_or("Untitled event")
            )
        })
        .collect();
    if events.is_empty() {
        return "No upcoming events.".into();
    }
    let mut text = String::new();
    if calendar["nextPageToken"].is_string() {
        text.push_str(&format!(
            "Only the first {} upcoming events were read; there are more.\n\n",
            events.len()
        ));
    }
    text.push_str(&events.join("\n"));
    text
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_what_is_a_message_id_goes_into_an_address() {
        let list = json!({ "messages": [
            { "id": "19a1b2c3" }, { "id": "../../etc" }, { "id": "ABCDEF01" }, { "threadId": "x" },
        ] });
        assert_eq!(message_ids(&list), ["19a1b2c3", "ABCDEF01"]);
        assert!(message_ids(&json!({})).is_empty());
    }

    #[test]
    fn many_messages_are_read_at_once_and_told_in_the_order_of_their_ids() {
        let ids: Vec<String> = (0..37).map(|n| format!("{n:04x}")).collect();
        let read = read_all(&ids, WORKERS, |id| {
            if id.ends_with('7') {
                Err(format!("HTTP 500 for {id}"))
            } else {
                Ok(format!("message {id}"))
            }
        });
        assert_eq!(read.len(), 37);
        for (id, read) in ids.iter().zip(&read) {
            match read {
                Ok(text) => assert_eq!(text, &format!("message {id}")),
                Err(error) => assert!(id.ends_with('7') && error.contains(id.as_str())),
            }
        }
        assert!(read_all(&[], WORKERS, |_| Ok(String::new())).is_empty());
        // More workers than messages, and none at all.
        assert_eq!(read_all(&ids[..3], 8, |id| Ok(id.into())).len(), 3);
        assert_eq!(read_all(&ids[..3], 0, |id| Ok(id.into())).len(), 3);
    }

    #[test]
    fn a_message_is_told_by_its_subject_sender_date_and_start() {
        let message = json!({
            "snippet": "Can we meet on Tuesday?",
            "payload": { "headers": [
                { "name": "subject", "value": "Meeting" },
                { "name": "From", "value": "Ann <ann@example.test>" },
                { "name": "Date", "value": "Mon, 7 Dec 2026 09:00:00 +0000" },
            ] },
        });
        assert_eq!(
            message_text(&message),
            "Meeting\nAnn <ann@example.test> · Mon, 7 Dec 2026 09:00:00 +0000\nCan we meet on Tuesday?"
        );
    }

    /// The tool read the five newest messages and the ten next events, and a run asked for the meeting requests of a week never knew there
    /// were more. What says a read is partial comes before the messages.
    #[test]
    fn a_read_that_is_partial_says_so_before_the_messages() {
        let read = vec![
            Ok("one".to_owned()),
            Err("HTTP 429".to_owned()),
            Ok("three".to_owned()),
        ];
        let list = json!({ "nextPageToken": "next" });
        let text = gmail_text(&list, read).unwrap();
        assert_eq!(
            text,
            "Only the 500 newest inbox messages were read; there are more.\n\n1 of 3 messages could not be read (HTTP 429).\n\none\n\nthree"
        );
        // A complete read is the messages, and one that read none is the error of the first.
        assert_eq!(
            gmail_text(&json!({}), vec![Ok("one".into())]).unwrap(),
            "one"
        );
        assert_eq!(
            gmail_text(&json!({}), Vec::new()).unwrap(),
            "No recent messages."
        );
        assert_eq!(
            gmail_text(
                &json!({}),
                vec![Err("HTTP 401".into()), Err("HTTP 500".into())]
            )
            .unwrap_err(),
            "HTTP 401"
        );
    }

    #[test]
    fn events_are_told_by_their_start_and_what_they_are_called() {
        let calendar = json!({ "items": [
            { "start": { "dateTime": "2026-12-09T09:00:00+09:00" }, "summary": "Stand-up" },
            { "start": { "date": "2026-12-10" } },
        ] });
        assert_eq!(
            calendar_text(&calendar),
            "2026-12-09T09:00:00+09:00 · Stand-up\n2026-12-10 · Untitled event"
        );
        assert_eq!(
            calendar_text(&json!({ "items": [] })),
            "No upcoming events."
        );
        let more = json!({ "items": [{ "start": { "date": "2026-12-10" }, "summary": "A" }], "nextPageToken": "t" });
        assert_eq!(
            calendar_text(&more),
            "Only the first 1 upcoming events were read; there are more.\n\n2026-12-10 · A"
        );
    }
}
