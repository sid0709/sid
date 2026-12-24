//! What setup shows: one window of its own that shows one page after another (installing with a
//! bar, Sid is open, ready, removing), and plain message boxes for what went wrong.

mod canvas;
mod look;
mod paint;
mod procedure;
mod window;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW,
};
use windows::core::PCWSTR;

use window::{Button, Check, Page};

const TITLE: &str = "Sid Setup";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Draw at the screen's own scale.
pub(crate) fn prepare() {
    // SAFETY: it takes a constant. An older Windows that refuses it draws scaled up.
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

pub(crate) fn error(text: &str) {
    let (text, title) = (wide(text), wide(TITLE));
    // SAFETY: both strings are NUL-terminated and outlive the call.
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(text.as_ptr()),
            PCWSTR(title.as_ptr()),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}

/// How far the work is, which its thread writes and the window reads.
#[derive(Default)]
pub(crate) struct Progress {
    at: Mutex<(u32, &'static str)>,
    done: AtomicBool,
}

impl Progress {
    fn set(&self, percent: u32, step: &'static str) {
        *self.at.lock().unwrap_or_else(PoisonError::into_inner) = (percent.min(100), step);
    }

    pub(super) fn at(&self) -> (u32, &'static str) {
        *self.at.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn done(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }
}

/// Marks the work finished however it ends, so that the window never waits for a thread that is gone.
struct Finished(Arc<Progress>);

impl Drop for Finished {
    fn drop(&mut self) {
        self.0.done.store(true, Ordering::Release);
    }
}

/// What the person chose once Sid was in place.
pub(crate) struct Ready {
    pub(crate) shortcut: bool,
    pub(crate) default_browser: bool,
    pub(crate) open: bool,
}

/// The setup window.
pub(crate) struct Setup {
    window: window::Window,
}

impl Setup {
    pub(crate) fn open() -> Result<Self, String> {
        Ok(Self {
            window: window::Window::open(TITLE)?,
        })
    }

    /// `title` with a bar, while `work` runs on its own thread and says how far it is.
    pub(crate) fn while_working<T: Send>(
        &mut self,
        title: &str,
        body: &str,
        work: impl FnOnce(&dyn Fn(u32, &'static str)) -> T + Send,
    ) -> Result<T, String> {
        let progress = Arc::new(Progress::default());
        std::thread::scope(|scope| {
            let finished = Finished(progress.clone());
            let working = scope.spawn(move || {
                let progress = &finished.0;
                work(&|percent, step| progress.set(percent, step))
            });
            self.window.show(Page {
                icon: (52, 92),
                title,
                body,
                progress: Some(progress.clone()),
                version: true,
                checks: Vec::new(),
                buttons: Vec::new(),
            });
            working
                .join()
                .map_err(|_| "Setup stopped unexpectedly.".to_owned())
        })
    }

    /// "Sid is open": whether to try again.
    pub(crate) fn running(&mut self, body: &str) -> bool {
        let answer = self.window.show(Page {
            icon: (70, 72),
            title: "Sid is open",
            body,
            progress: None,
            version: false,
            checks: Vec::new(),
            buttons: vec![
                Button::new("Cancel", false, 110),
                Button::new("Try again", true, 150),
            ],
        });
        answer.button == Some(1)
    }

    /// "Sid is ready": the choices, the desktop shortcut ticked as `shortcut`.
    pub(crate) fn ready(&mut self, shortcut: bool) -> Ready {
        let answer = self.window.show(Page {
            icon: (44, 72),
            title: "Sid is ready",
            body: "Sid opens from the Start menu and updates itself.",
            progress: None,
            version: false,
            checks: vec![
                Check::new("Add a desktop shortcut", "", shortcut),
                Check::new("Make Sid my default browser", "Opens Windows Settings", false),
            ],
            buttons: vec![
                Button::new("Close", false, 96),
                Button::new("Open Sid", true, 148),
            ],
        });
        Ready {
            shortcut: answer.checked.first().copied().unwrap_or(false),
            default_browser: answer.checked.get(1).copied().unwrap_or(false),
            open: answer.button == Some(1),
        }
    }

    /// "Remove Sid?": none when the person keeps it, else whether their data goes too.
    pub(crate) fn remove(&mut self) -> Option<bool> {
        let answer = self.window.show(Page {
            icon: (58, 72),
            title: "Remove Sid?",
            body: "Your profiles, bookmarks and passwords stay on this computer.",
            progress: None,
            version: false,
            checks: vec![Check::new(
                "Also delete my Sid data",
                "Profiles, history and saved passwords. This cannot be undone.",
                false,
            )],
            buttons: vec![
                Button::new("Cancel", false, 110),
                Button::new("Remove Sid", true, 150),
            ],
        });
        (answer.button == Some(1)).then(|| answer.checked.first().copied().unwrap_or(false))
    }

    pub(crate) fn removed(&mut self) {
        self.window.show(Page {
            icon: (70, 72),
            title: "Sid was removed",
            body: "You can install it again from helpmesid.com.",
            progress: None,
            version: false,
            checks: Vec::new(),
            buttons: vec![Button::new("Close", true, 120)],
        });
    }
}
