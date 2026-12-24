use std::sync::mpsc;

use platform_windows::speech::{self, Event as WindowsEvent};

use super::{Command, Event, Mode, Session};

pub(super) fn available() -> bool {
    speech::available()
}

pub(super) fn mode(_: &str) -> Option<Mode> {
    Some(Mode::Online)
}

pub(super) fn start(language: &str, mode: Mode) -> Option<Session> {
    if mode != Mode::Online {
        return None;
    }
    let (sender, events) = mpsc::channel();
    let dictation = speech::start(language, move |event| {
        let event = match event {
            WindowsEvent::Listening => Event::Listening,
            WindowsEvent::Partial(text) => Event::Transcript {
                text,
                finished: false,
            },
            WindowsEvent::Finished(text) => Event::Transcript {
                text,
                finished: true,
            },
            WindowsEvent::PermissionDenied => Event::PermissionDenied,
            WindowsEvent::PrivacyOff => Event::PrivacyOff,
            WindowsEvent::Unavailable => Event::Unavailable,
            WindowsEvent::Failed => Event::Failed,
        };
        let _ = sender.send(event);
    })
    .ok()?;
    Some(Session {
        events,
        command: Box::new(move |command| {
            if matches!(command, Command::Stop) {
                dictation.stop();
            }
        }),
    })
}
