//! The calls themselves: each goes to the window as an event, is made from the hidden page, and comes back
//! as a status and text. A page that is not of the site yet is waited for; a busy answer is tried again,
//! for a read; a signed-out answer is told in words the run can act on.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use engine_cef::{PageReply, SessionCall};
use serde_json::Value;

use super::super::Event;
use crate::services::notion_session::{Transport, WRITE_ENDPOINT};

/// What the window answers while the hidden page is being made.
pub(super) const OPENING: &str = "The session page is still opening.";
/// What a run is stopped with: the same word the browser uses.
const STOPPED: &str = "Stopped.";
/// Answers that mean "not now" rather than "no": tried again for a read.
const BUSY: [u64; 5] = [429, 500, 502, 503, 504];
const RETRIES: u32 = 2;
/// How long a call waits for the hidden page to be of the site, and for the site to answer.
const OPEN_FOR: Duration = Duration::from_secs(20);
const ANSWER_FOR: Duration = Duration::from_secs(60);

/// What the person is told is wrong when Notion does not take the browser's session.
const SIGNED_OUT: &str = "Notion did not accept this browser's session (HTTP {status}): the person is signed out or the sign-in expired. Open Notion in the browser, ask the person to sign in there (stop with need_person, reason credentials), then call the tool again.";

pub(in super::super) struct Channel {
    events: Sender<Event>,
    cancelled: Arc<AtomicBool>,
    origin: &'static str,
    /// The waits between looks at a page still opening and between tries of a busy answer, and how long
    /// the page is given to open.
    poll: Duration,
    backoff: Duration,
    open_for: Duration,
}

/// What one trip to the hidden page came back with.
enum Trip {
    /// The page is not ready, or not of the site yet; `why` says what it showed.
    Waiting(String),
    Answer {
        status: u64,
        text: String,
        cut: bool,
    },
}

impl Channel {
    pub(in super::super) fn new(
        events: Sender<Event>,
        cancelled: Arc<AtomicBool>,
        origin: &'static str,
    ) -> Self {
        Self {
            events,
            cancelled,
            origin,
            poll: Duration::from_millis(120),
            backoff: Duration::from_millis(900),
            open_for: OPEN_FOR,
        }
    }

    #[cfg(test)]
    pub(in super::super) fn quick(mut self) -> Self {
        self.poll = Duration::from_millis(2);
        self.backoff = Duration::from_millis(2);
        self.open_for = Duration::from_millis(60);
        self
    }

    fn check(&self) -> Result<(), String> {
        if self.cancelled.load(Ordering::Acquire) {
            Err(STOPPED.into())
        } else {
            Ok(())
        }
    }

    fn pause(&self, wait: Duration) -> Result<(), String> {
        let until = Instant::now() + wait;
        while Instant::now() < until {
            self.check()?;
            thread::sleep(
                until
                    .saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(40)),
            );
        }
        self.check()
    }

    fn trip(&self, call: &SessionCall) -> Result<Trip, String> {
        let (reply, answer) = mpsc::channel::<PageReply>();
        self.events
            .send(Event::Session(call.clone(), reply))
            .map_err(|_| "The window closed.".to_owned())?;
        match answer.recv_timeout(ANSWER_FOR) {
            Ok(Ok(value)) => Ok(read(&value)),
            // Nothing the window says before the page is up is final.
            Ok(Err(why)) => Ok(Trip::Waiting(why)),
            Err(RecvTimeoutError::Timeout) => Err("Notion did not answer in time.".into()),
            Err(RecvTimeoutError::Disconnected) => Err("The window closed.".into()),
        }
    }
}

/// What the page's script answered: its value as DevTools returns it.
fn read(reply: &Value) -> Trip {
    let Some(value) = reply
        .pointer("/result/value")
        .filter(|value| value.is_object())
    else {
        return Trip::Waiting("the page gave no answer".into());
    };
    if let Some(shown) = value["wrongOrigin"].as_str() {
        return Trip::Waiting(format!("the hidden page showed {shown}"));
    }
    if let Some(failed) = value["failed"].as_str() {
        // A rule of the page's content security policy that forbade the request is said as that.
        let text = match value["blocked"].as_str() {
            Some(rule) => format!("the site's content security policy ({rule}) forbids it"),
            None => failed.to_owned(),
        };
        return Trip::Answer {
            status: 0,
            text,
            cut: false,
        };
    }
    let Some(status) = value["status"].as_u64() else {
        return Trip::Waiting("the page answered without a status".into());
    };
    Trip::Answer {
        status,
        text: value["text"].as_str().unwrap_or_default().to_owned(),
        cut: value["cut"].as_bool().unwrap_or(false),
    }
}

impl Transport for Channel {
    fn post(&self, endpoint: &str, body: &Value) -> Result<Value, String> {
        let call = SessionCall::post(self.origin, endpoint, body)?;
        let (started, mut tries) = (Instant::now(), 0);
        loop {
            self.check()?;
            match self.trip(&call)? {
                Trip::Waiting(why) => {
                    if started.elapsed() >= self.open_for {
                        return Err(format!(
                            "Notion's page could not be opened in the browser ({why}). Try again, or use the browser."
                        ));
                    }
                    self.pause(self.poll)?;
                }
                Trip::Answer {
                    status: 0, text, ..
                } => {
                    return Err(format!(
                        "The request to Notion failed in the browser: {}.",
                        clip(&text, 120)
                    ));
                }
                Trip::Answer { cut: true, .. } => {
                    return Err(format!(
                        "Notion's answer to {endpoint} was larger than Sid reads. Ask for less."
                    ));
                }
                // A write that Notion took answers with nothing at all, or with `{}`.
                Trip::Answer { status, text, .. }
                    if (200..300).contains(&status) && text.trim().is_empty() =>
                {
                    return Ok(Value::Object(Default::default()));
                }
                Trip::Answer { status, text, .. } if (200..300).contains(&status) => {
                    return serde_json::from_str(&text).map_err(|_| {
                        format!("Notion answered {endpoint} with something that is not JSON (starts: {}).", clip(&text, 60))
                    });
                }
                // Only 401 says the person is signed out: a 403 is a page or an action they may not have.
                Trip::Answer { status: 401, .. } => {
                    return Err(SIGNED_OUT.replace("{status}", "401"));
                }
                Trip::Answer { status, text, .. } => {
                    // The write is the one request never tried again on its own: how far it got is not known.
                    if BUSY.contains(&status) && endpoint != WRITE_ENDPOINT && tries < RETRIES {
                        tries += 1;
                        self.pause(self.backoff * tries)?;
                        continue;
                    }
                    let mut told =
                        format!("Notion answered HTTP {status} for {endpoint}{}", why(&text));
                    if status == 403 {
                        told.push_str(". The signed-in person may not have access to it");
                    }
                    // A write that failed is told to be read before it is tried again by the tool that made it.
                    return Err(told);
                }
            }
        }
    }
}

/// What a failed answer says. A Notion error is told by its name and message, as ": name: message".
/// An answer without them is told by its shape alone (empty, not JSON, or the names of its keys),
/// so that a failure that carries no words is still one that can be told apart; its values are
/// never repeated.
fn why(text: &str) -> String {
    if text.trim().is_empty() {
        return " (empty answer)".into();
    }
    let Ok(body) = serde_json::from_str::<Value>(text) else {
        return format!(" (answer is not JSON; starts: {})", clip(text, 60));
    };
    let part = |key| {
        body[key]
            .as_str()
            .map(str::trim)
            .filter(|word| !word.is_empty())
    };
    let words: Vec<&str> = [part("name"), part("message")]
        .into_iter()
        .flatten()
        .collect();
    if !words.is_empty() {
        return format!(": {}", clip(&words.join(": "), 200));
    }
    match body.as_object().filter(|map| !map.is_empty()) {
        Some(map) => {
            let mut keys: Vec<&str> = map.keys().map(String::as_str).collect();
            keys.sort_unstable();
            keys.truncate(8);
            format!(" (answer keys: {})", keys.join(", "))
        }
        None => " (answer has no message)".into(),
    }
}

fn clip(text: &str, limit: usize) -> String {
    let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= limit {
        one
    } else {
        format!("{}…", one.chars().take(limit).collect::<String>())
    }
}
