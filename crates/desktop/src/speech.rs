//! Native dictation for a composer. Audio stays in the platform adapter.

use std::sync::OnceLock;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as platform;

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod platform {
    use super::{Mode, Session};

    pub(super) fn available() -> bool {
        false
    }

    pub(super) fn mode(_: &str) -> Option<Mode> {
        None
    }

    pub(super) fn start(_: &str, _: Mode) -> Option<Session> {
        None
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    OnDevice,
    #[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
    Online,
}

#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
pub(crate) enum Event {
    Listening,
    Transcript {
        text: String,
        finished: bool,
    },
    PermissionDenied,
    /// Online speech recognition is off in Windows Settings.
    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    PrivacyOff,
    Unavailable,
    Failed,
    /// Siri and Dictation are off in the system's settings, which the system's recognition needs.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    DictationOff,
}

pub(crate) struct Session {
    events: std::sync::mpsc::Receiver<Event>,
    command: Box<dyn Fn(Command)>,
}

#[derive(Clone, Copy)]
enum Command {
    Stop,
    Cancel,
}

impl Session {
    pub(crate) fn event(&self) -> Result<Event, std::sync::mpsc::TryRecvError> {
        self.events.try_recv()
    }

    pub(crate) fn stop(&self) {
        (self.command)(Command::Stop);
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        (self.command)(Command::Cancel);
    }
}

pub(crate) fn available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(platform::available)
}

pub(crate) fn mode(language: &str) -> Option<Mode> {
    available().then(|| platform::mode(language)).flatten()
}

pub(crate) fn start(language: &str, mode: Mode) -> Option<Session> {
    platform::start(language, mode)
}

pub(crate) fn language(korean: bool) -> &'static str {
    if korean { "ko-KR" } else { "en-US" }
}

#[cfg(test)]
mod tests {
    #[test]
    fn recognition_follows_sids_language() {
        assert_eq!(super::language(false), "en-US");
        assert_eq!(super::language(true), "ko-KR");
    }
}
