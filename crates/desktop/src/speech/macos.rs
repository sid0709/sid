//! The main-thread Speech framework session, with a channel for its UTF-8 events.

use std::{
    ffi::{CStr, CString, c_char},
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Sender},
    },
};

use super::{Command, Event, Mode, Session};

type EventCallback = extern "C" fn(u64, i32, *const c_char);

unsafe extern "C" {
    fn sid_speech_available() -> bool;
    fn sid_speech_mode(language: *const c_char) -> i32;
    fn sid_speech_start(
        id: u64,
        language: *const c_char,
        online: bool,
        callback: EventCallback,
    ) -> bool;
    fn sid_speech_stop(id: u64);
    fn sid_speech_cancel(id: u64);
}

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
static EVENTS: Mutex<Option<(u64, Sender<Event>)>> = Mutex::new(None);

pub(super) fn available() -> bool {
    // SAFETY: this only reads the main bundle's usage strings.
    unsafe { sid_speech_available() }
}

pub(super) fn mode(language: &str) -> Option<Mode> {
    let language = CString::new(language).ok()?;
    // SAFETY: the native code reads this valid C string during the call.
    match unsafe { sid_speech_mode(language.as_ptr()) } {
        1 => Some(Mode::OnDevice),
        2 => Some(Mode::Online),
        _ => None,
    }
}

pub(super) fn start(language: &str, mode: Mode) -> Option<Session> {
    let language = CString::new(language).ok()?;
    let id = NEXT_SESSION.fetch_add(1, Ordering::Relaxed);
    let (sender, events) = mpsc::channel();
    {
        let mut active = EVENTS.lock().ok()?;
        if active.is_some() {
            return None;
        }
        *active = Some((id, sender));
    }
    // SAFETY: the native code reads the language during the call and retains only the id and
    // static callback. The composer starts, stops and drops the session on the UI thread.
    if !unsafe { sid_speech_start(id, language.as_ptr(), mode == Mode::Online, receive) } {
        clear(id);
        return None;
    }
    Some(Session {
        events,
        command: Box::new(move |command| {
            // SAFETY: operations apply only to the capture with this id on the UI thread.
            match command {
                Command::Stop => unsafe { sid_speech_stop(id) },
                Command::Cancel => {
                    clear(id);
                    unsafe { sid_speech_cancel(id) };
                }
            }
        }),
    })
}

fn clear(id: u64) {
    if let Ok(mut active) = EVENTS.lock()
        && active.as_ref().is_some_and(|(current, _)| *current == id)
    {
        *active = None;
    }
}

extern "C" fn receive(id: u64, kind: i32, text: *const c_char) {
    let text = || {
        if text.is_null() {
            return String::new();
        }
        // SAFETY: the adapter calls this synchronously with its live NSString UTF-8 buffer.
        let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
        text.chars().take(4_096).collect()
    };
    let event = match kind {
        1 => Event::Listening,
        2 | 3 => Event::Transcript {
            text: text(),
            finished: kind == 3,
        },
        4 => Event::PermissionDenied,
        5 => Event::Unavailable,
        6 => {
            // Why, as the system said it, for the diagnostics log: the panel says it stopped.
            engine_cef::diagnostic("voice", &format!("voice input failed: {}", text()));
            Event::Failed
        }
        7 => Event::DictationOff,
        _ => return,
    };
    if let Ok(active) = EVENTS.lock()
        && let Some((_, events)) = active.as_ref().filter(|(current, _)| *current == id)
    {
        let _ = events.send(event);
    }
}
