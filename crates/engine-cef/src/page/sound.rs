//! Whether a page is playing sound. The page is asked now and then through DevTools, which
//! reads its media elements and media session. Sound made with Web Audio alone is not seen.
//! This is read-only and leaves the page's audio output as it is.

use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

use serde_json::Value;

use crate::{PageReply, PageRequest};

use super::Page;

/// How often a page is asked whether it is playing sound.
const EVERY: Duration = Duration::from_secs(4);
/// How long a question may wait for its answer before it is given up.
const WAIT: Duration = Duration::from_secs(3);
/// How recent an answer must be to decide that a hidden page may be discarded.
const FRESH: Duration = Duration::from_secs(10);

#[derive(Default)]
pub(super) struct Sound {
    /// The question on its way, and when it was asked.
    pending: Option<(Instant, Receiver<PageReply>)>,
    /// When the last question was asked.
    asked: Option<Instant>,
    /// The last answer, with when its question was asked.
    answer: Option<(Instant, bool)>,
    /// Whether the shell was last told the page was playing sound.
    reported: bool,
}

impl Page {
    /// Asks the page now and then whether it is playing sound. Returns the new state when it
    /// differs from the last one reported, so that the shell is told only of changes.
    pub(crate) fn sample_sound(&mut self) -> Option<bool> {
        if self.closing || self.is_frozen() {
            return None;
        }
        if let Some((asked, reply)) = self.sound.pending.take() {
            match reply.try_recv() {
                Ok(Ok(value)) => {
                    let playing =
                        value.pointer("/result/value").and_then(Value::as_bool) == Some(true);
                    self.sound.answer = Some((asked, playing));
                    return self.report_sound(playing);
                }
                Err(TryRecvError::Empty) if asked.elapsed() < WAIT => {
                    self.sound.pending = Some((asked, reply));
                    return None;
                }
                // Refused or given up: the next question follows after the interval.
                _ => {}
            }
        }
        if self.sound.asked.is_some_and(|at| at.elapsed() < EVERY) {
            return None;
        }
        self.sound.asked = Some(Instant::now());
        if !self.address().starts_with("http") {
            return None;
        }
        let (sender, reply) = mpsc::channel();
        self.devtools(PageRequest::IsAudible, sender);
        self.sound.pending = Some((Instant::now(), reply));
        None
    }

    fn report_sound(&mut self, playing: bool) -> Option<bool> {
        if self.sound.reported == playing {
            return None;
        }
        self.sound.reported = playing;
        Some(playing)
    }

    /// Whether the page was playing sound, by a fresh answer to a question asked at or after
    /// `since`. None when there is no such answer, so that nothing is decided on old news.
    pub(crate) fn playing_since(&self, since: Instant) -> Option<bool> {
        self.sound
            .answer
            .filter(|(asked, _)| *asked >= since && asked.elapsed() < FRESH)
            .map(|(_, playing)| playing)
    }
}
