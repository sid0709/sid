use super::{Account, CALENDAR, GMAIL, http};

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
            &format!("{base}?maxResults=5&labelIds=INBOX"),
            &self.tokens.access,
        )?;
        let items = list["messages"].as_array().into_iter().flatten().take(5);
        let mut lines = Vec::new();
        for item in items {
            let Some(id) = item["id"]
                .as_str()
                .filter(|id| id.bytes().all(|c| c.is_ascii_hexdigit()))
            else {
                continue;
            };
            let message = http::get_json(
                &format!(
                    "{base}/{id}?format=metadata&metadataHeaders=Subject&metadataHeaders=From&metadataHeaders=Date"
                ),
                &self.tokens.access,
            )?;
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
            lines.push(format!(
                "{}\n{} · {}\n{}",
                header("Subject"),
                header("From"),
                header("Date"),
                message["snippet"].as_str().unwrap_or("")
            ));
        }
        Ok(if lines.is_empty() {
            "No recent messages.".into()
        } else {
            lines.join("\n\n")
        })
    }

    fn calendar(&self) -> Result<String, String> {
        let mut url =
            url::Url::parse("https://www.googleapis.com/calendar/v3/calendars/primary/events")
                .map_err(|_| "Google Calendar's address is invalid.")?;
        let now = time::OffsetDateTime::now_utc()
            .format(&time::format_description::well_known::Rfc3339)
            .map_err(|_| "Could not format the current date.")?;
        url.query_pairs_mut().extend_pairs([
            ("maxResults", "10"),
            ("timeMin", &now),
            ("singleEvents", "true"),
            ("orderBy", "startTime"),
        ]);
        let calendar = http::get_json(url.as_str(), &self.tokens.access)?;
        let events: Vec<_> = calendar["items"]
            .as_array()
            .into_iter()
            .flatten()
            .take(10)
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
        Ok(if events.is_empty() {
            "No upcoming events.".into()
        } else {
            events.join("\n")
        })
    }
}
