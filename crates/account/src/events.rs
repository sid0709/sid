//! Server-sent events and the long-poll fallback: the nudges that tell a device to sync (protocol 9).

use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader, Read},
    sync::atomic::{AtomicBool, Ordering},
    time::Duration,
};

use serde::Deserialize;

use crate::{
    backoff::Backoff,
    client::Account,
    error::{Error, Result},
    protocol::Collection,
    transport::Method,
};

/// How long a stream is expected to stay open at most (the server closes it after five minutes).
const STREAM_LIFETIME: Duration = Duration::from_secs(6 * 60);
/// The longest line accepted from the stream.
const MAX_LINE: u64 = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerEvent {
    /// The stream is open; the heads and inbox position as the server sees them.
    Ready {
        heads: BTreeMap<String, u64>,
        inbox: u64,
    },
    /// A collection has a new head: sync it.
    Sync { collection: Collection, head: u64 },
    /// A message arrived in this device's inbox.
    Inbox { id: String, seq: u64 },
    /// Events may have been missed: sync everything and look into the inbox.
    Resync,
    /// A device without the account key asks for it (`sid-server/docs/federated-sign-in.md` 4.3): look at the join
    /// requests. The id is empty when the long-poll fallback noticed it.
    Join { id: String },
    /// A join request moved on: one being answered here, or shown, may have changed.
    JoinUpdate { id: String },
    /// A deletion of the account was asked for or cancelled: look at `Account::deletion`.
    Deletion,
    /// A keep-alive.
    Ping,
}

/// One event as the stream wrote it.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct RawEvent {
    pub name: String,
    pub data: String,
}

/// Reads the event-stream format line by line.
#[derive(Default)]
pub struct SseParser {
    name: String,
    data: Vec<String>,
}

impl SseParser {
    /// Takes one line (without its newline); an event when the line was the blank one that ends it, or a ping for a
    /// comment.
    pub fn line(&mut self, line: &str) -> Option<RawEvent> {
        let line = line.trim_end_matches('\r');
        if line.is_empty() {
            if self.name.is_empty() && self.data.is_empty() {
                return None;
            }
            let event = RawEvent {
                name: std::mem::take(&mut self.name),
                data: std::mem::take(&mut self.data).join("\n"),
            };
            return Some(event);
        }
        if line.starts_with(':') {
            return Some(RawEvent {
                name: "ping".into(),
                data: String::new(),
            });
        }
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "event" => self.name = value.to_owned(),
            "data" => self.data.push(value.to_owned()),
            _ => {}
        }
        None
    }
}

#[derive(Deserialize)]
struct ReadyData {
    #[serde(default)]
    heads: BTreeMap<String, u64>,
    #[serde(default)]
    inbox: u64,
}

#[derive(Deserialize)]
struct SyncData {
    collection: String,
    head: u64,
}

#[derive(Deserialize)]
struct InboxData {
    id: String,
    seq: u64,
}

#[derive(Deserialize)]
struct JoinData {
    id: String,
}

/// The typed event of a raw one; none for kinds this library does not know (a newer server).
pub fn interpret(raw: &RawEvent) -> Option<ServerEvent> {
    match raw.name.as_str() {
        "ping" => Some(ServerEvent::Ping),
        "resync" => Some(ServerEvent::Resync),
        "ready" => {
            let data: ReadyData = serde_json::from_str(&raw.data).ok()?;
            Some(ServerEvent::Ready {
                heads: data.heads,
                inbox: data.inbox,
            })
        }
        "sync" => {
            let data: SyncData = serde_json::from_str(&raw.data).ok()?;
            Some(ServerEvent::Sync {
                collection: Collection::from_name(&data.collection)?,
                head: data.head,
            })
        }
        "inbox" => {
            let data: InboxData = serde_json::from_str(&raw.data).ok()?;
            Some(ServerEvent::Inbox {
                id: data.id,
                seq: data.seq,
            })
        }
        "deletion" => Some(ServerEvent::Deletion),
        "join" | "join-update" => {
            let data: JoinData = serde_json::from_str(&raw.data).ok()?;
            Some(if raw.name == "join" {
                ServerEvent::Join { id: data.id }
            } else {
                ServerEvent::JoinUpdate { id: data.id }
            })
        }
        _ => None,
    }
}

/// An open event stream.
pub struct EventStream {
    reader: BufReader<Box<dyn Read + Send>>,
    parser: SseParser,
}

impl EventStream {
    pub fn new(reader: Box<dyn Read + Send>) -> Self {
        Self {
            reader: BufReader::new(reader),
            parser: SseParser::default(),
        }
    }

    /// The next event; `None` when the server closed the stream.
    pub fn next_event(&mut self) -> Result<Option<ServerEvent>> {
        loop {
            let mut line = String::new();
            let read = (&mut self.reader)
                .take(MAX_LINE)
                .read_line(&mut line)
                .map_err(|error| Error::Network(error.to_string()))?;
            if read == 0 {
                return Ok(None);
            }
            if !line.ends_with('\n') && read as u64 >= MAX_LINE {
                return Err(Error::Protocol(
                    "a line of the event stream is too long".into(),
                ));
            }
            let line = line.trim_end_matches('\n');
            if let Some(raw) = self.parser.line(line)
                && let Some(event) = interpret(&raw)
            {
                return Ok(Some(event));
            }
        }
    }
}

/// What a long poll found.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct PollOutcome {
    pub changed: bool,
    pub heads: BTreeMap<String, u64>,
    pub inbox: u64,
    /// A device asks for the account key.
    pub join: bool,
    /// A deletion of the account was asked for or cancelled.
    pub deletion: bool,
}

#[derive(Deserialize)]
struct PollWire {
    changed: bool,
    #[serde(default)]
    heads: BTreeMap<String, u64>,
    #[serde(default)]
    inbox: u64,
    #[serde(default)]
    join: bool,
    #[serde(default)]
    deletion: bool,
}

impl Account {
    /// A short-lived bearer request for a platform HTTP client that owns the event stream.
    /// The caller must not redirect or keep the authorization header.
    pub fn events_request(&self, refresh: bool) -> Result<crate::transport::HttpRequest> {
        let token = zeroize::Zeroizing::new(self.access_token(refresh)?);
        Ok(self
            .api()
            .stream_request("/v1/events", &token, STREAM_LIFETIME))
    }

    /// Opens the event stream. Blocks until the headers arrive; the events are read from the returned stream.
    pub fn open_events(&self) -> Result<EventStream> {
        match self.api().open_stream(self.events_request(false)?) {
            Err(Error::Api { status: 401, .. }) => {
                let stream = self.api().open_stream(self.events_request(true)?)?;
                Ok(EventStream::new(stream.reader))
            }
            other => Ok(EventStream::new(other?.reader)),
        }
    }

    /// Waits up to `wait_seconds` for a change beyond the heads and inbox position the caller knows.
    pub fn poll_changes(
        &self,
        known_heads: &BTreeMap<String, u64>,
        inbox: u64,
        wait_seconds: u64,
    ) -> Result<PollOutcome> {
        let heads: Vec<String> = known_heads
            .iter()
            .map(|(name, head)| format!("{name}:{head}"))
            .collect();
        let path = format!(
            "/v1/events/poll?wait={}&heads={}&inbox={inbox}",
            wait_seconds.min(30),
            heads.join(",")
        );
        let answer: PollWire = self.authed(Method::Get, &path, None::<&()>)?;
        Ok(PollOutcome {
            changed: answer.changed,
            heads: answer.heads,
            inbox: answer.inbox,
            join: answer.join,
            deletion: answer.deletion,
        })
    }

    /// Calls `on_event` for every nudge until `stop` is set, reconnecting with backoff, and falling back to long
    /// polls when streams keep failing. A stop is noticed at the next event or keep-alive (within about twenty
    /// seconds). Returns an error only when the device was signed out.
    pub fn watch(&self, stop: &AtomicBool, mut on_event: impl FnMut(ServerEvent)) -> Result<()> {
        let mut backoff = Backoff::new();
        let mut stream_failures = 0u32;
        let mut heads: BTreeMap<String, u64> = BTreeMap::new();
        let mut inbox = 0u64;
        while !stop.load(Ordering::Relaxed) {
            if stream_failures >= 3 {
                // Streams do not work on this network: ask with long polls instead, and try a stream again later.
                for _ in 0..10 {
                    if stop.load(Ordering::Relaxed) {
                        return Ok(());
                    }
                    match self.poll_changes(&heads, inbox, 25) {
                        Ok(outcome) if outcome.changed => {
                            backoff.succeeded();
                            for (name, head) in &outcome.heads {
                                if heads.get(name).is_none_or(|known| head > known)
                                    && let Some(collection) = Collection::from_name(name)
                                {
                                    on_event(ServerEvent::Sync {
                                        collection,
                                        head: *head,
                                    });
                                }
                            }
                            if outcome.inbox > inbox {
                                on_event(ServerEvent::Inbox {
                                    id: String::new(),
                                    seq: outcome.inbox,
                                });
                            }
                            if outcome.join {
                                on_event(ServerEvent::Join { id: String::new() });
                            }
                            if outcome.deletion {
                                on_event(ServerEvent::Deletion);
                            }
                            heads = outcome.heads;
                            inbox = outcome.inbox;
                        }
                        Ok(_) => backoff.succeeded(),
                        Err(Error::SignedOut) => return Err(Error::SignedOut),
                        Err(_) => sleep_unless_stopped(stop, backoff.failed()),
                    }
                }
                stream_failures = 0;
                continue;
            }
            match self.open_events() {
                Ok(mut stream) => {
                    stream_failures = 0;
                    backoff.succeeded();
                    while let Ok(Some(event)) = stream.next_event() {
                        match &event {
                            ServerEvent::Ready {
                                heads: ready,
                                inbox: seq,
                            } => {
                                heads = ready.clone();
                                inbox = *seq;
                            }
                            ServerEvent::Sync { collection, head } => {
                                heads.insert(collection.name().to_owned(), *head);
                            }
                            ServerEvent::Inbox { seq, .. } => inbox = inbox.max(*seq),
                            _ => {}
                        }
                        if event != ServerEvent::Ping {
                            on_event(event);
                        }
                        if stop.load(Ordering::Relaxed) {
                            return Ok(());
                        }
                    }
                    sleep_unless_stopped(stop, Duration::from_secs(1));
                }
                Err(Error::SignedOut) => return Err(Error::SignedOut),
                Err(_) => {
                    stream_failures += 1;
                    sleep_unless_stopped(stop, backoff.failed());
                }
            }
        }
        Ok(())
    }
}

/// Sleeps for `duration` in short slices, ending early when `stop` is set.
fn sleep_unless_stopped(stop: &AtomicBool, duration: Duration) {
    let slice = Duration::from_millis(250);
    let mut left = duration;
    while left > Duration::ZERO && !stop.load(Ordering::Relaxed) {
        let step = left.min(slice);
        std::thread::sleep(step);
        left -= step;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn stream(text: &str) -> EventStream {
        EventStream::new(Box::new(Cursor::new(text.as_bytes().to_vec())))
    }

    #[test]
    fn the_stream_format_is_read_into_typed_events() {
        let mut events = stream(
            "event: ready\r\ndata: {\"device\":\"d\",\"heads\":{\"bookmarks\":3},\"inbox\":7}\r\n\r\n\
             : ping\n\n\
             event: sync\ndata: {\"collection\":\"history\",\"head\":9}\n\n\
             event: inbox\ndata: {\"id\":\"m1\",\"seq\":8}\n\n\
             event: resync\ndata: {}\n\n\
             event: from-the-future\ndata: {}\n\n\
             event: sync\ndata: {\"collection\":\"cards\",\"head\":1}\n\n",
        );
        assert_eq!(
            events.next_event().unwrap(),
            Some(ServerEvent::Ready {
                heads: BTreeMap::from([("bookmarks".to_owned(), 3)]),
                inbox: 7
            })
        );
        assert_eq!(events.next_event().unwrap(), Some(ServerEvent::Ping));
        assert_eq!(
            events.next_event().unwrap(),
            Some(ServerEvent::Sync {
                collection: Collection::History,
                head: 9
            })
        );
        assert_eq!(
            events.next_event().unwrap(),
            Some(ServerEvent::Inbox {
                id: "m1".into(),
                seq: 8
            })
        );
        assert_eq!(events.next_event().unwrap(), Some(ServerEvent::Resync));
        // An event of a kind this build does not know, and one for a collection it does not know, are skipped.
        assert_eq!(events.next_event().unwrap(), None);
    }

    #[test]
    fn join_requests_and_their_steps_are_read() {
        let mut events = stream(
            "event: join\ndata: {\"id\":\"j1\"}\n\n\
             event: join-update\ndata: {\"id\":\"j1\"}\n\n\
             event: join\ndata: {}\n\n\
             event: deletion\ndata: {}\n\n",
        );
        assert_eq!(
            events.next_event().unwrap(),
            Some(ServerEvent::Join { id: "j1".into() })
        );
        assert_eq!(
            events.next_event().unwrap(),
            Some(ServerEvent::JoinUpdate { id: "j1".into() })
        );
        // Without its id the event is not understood, and skipped.
        assert_eq!(events.next_event().unwrap(), Some(ServerEvent::Deletion));
        assert_eq!(events.next_event().unwrap(), None);
    }

    #[test]
    fn multi_line_data_is_joined_and_oversized_lines_are_refused() {
        let mut parser = SseParser::default();
        assert!(parser.line("event: x").is_none());
        assert!(parser.line("data: a").is_none());
        assert!(parser.line("data: b").is_none());
        assert_eq!(
            parser.line(""),
            Some(RawEvent {
                name: "x".into(),
                data: "a\nb".into()
            })
        );
        assert_eq!(parser.line(""), None);
        let long = format!("data: {}\n", "x".repeat(70_000));
        assert!(stream(&long).next_event().is_err());
    }
}
