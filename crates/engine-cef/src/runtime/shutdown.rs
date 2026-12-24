use std::{
    cell::Cell,
    future::Future,
    rc::Rc,
    time::{Duration, Instant},
};

use cef::ImplWindow as _;

use super::{Runtime, context::ContextGroup};
use crate::page::Page;

/// How long the engine runs on once Sid's pages have all closed, before it shuts down. Chromium
/// deletes the browser behind a Chrome-style page in a task of its own, after the page's window
/// is gone (CEF's `ChromeBrowserWidget::OnNativeWidgetDestroyed`). One still there when
/// `CefShutdown` tears its profile down is deleted with the profile, on memory the profile has
/// already freed, and Sid crashes on its way out. CEF's own sample app runs its message loop "for
/// a while" before `CefShutdown` for the same reason: ten turns, 50 ms apart.
const RUN_ON: Duration = Duration::from_millis(500);

pub(super) struct ClosingPages {
    pages: Vec<Page>,
    _group: Rc<ContextGroup>,
}

pub struct MessagePump {
    runtime: Runtime,
    run_on: RunOn,
}

/// What the quit loop does on one of its turns.
#[derive(Debug, PartialEq, Eq)]
enum Turn {
    /// Run the engine's work again.
    Wait,
    /// Shut the engine down.
    ShutDown,
    /// Quit without shutting the engine down: pages were still open at the deadline.
    GiveUp,
}

/// The time since Sid's pages were all found closed, while the engine runs on.
#[derive(Default)]
struct RunOn(Cell<Option<Instant>>);

impl RunOn {
    /// The turn for now, given whether Sid's pages are all closed and whether the quit's deadline
    /// has passed. A page that comes back starts the run-on again; the deadline cuts it short.
    fn turn(&self, drained: bool, timed_out: bool, now: Instant) -> Turn {
        if !drained {
            self.0.set(None);
            return if timed_out { Turn::GiveUp } else { Turn::Wait };
        }
        let since = self.0.get().unwrap_or(now);
        self.0.set(Some(since));
        if timed_out || now.saturating_duration_since(since) >= RUN_ON {
            Turn::ShutDown
        } else {
            Turn::Wait
        }
    }
}

impl Runtime {
    pub fn message_pump(&self) -> MessagePump {
        MessagePump {
            runtime: self.clone(),
            run_on: RunOn::default(),
        }
    }

    pub fn request_quit(&self) {
        self.0.quitting.set(true);
    }

    pub fn is_quitting(&self) -> bool {
        self.0.quitting.get()
    }

    pub(super) fn retire(&self, pages: Vec<Page>, group: Rc<ContextGroup>) {
        if !pages.is_empty() {
            self.0.retired.borrow_mut().push(ClosingPages {
                pages,
                _group: group,
            });
        }
    }
}

impl MessagePump {
    pub fn quit_requested(&self) -> bool {
        #[cfg(target_os = "macos")]
        if crate::host::macos::quit_requested() {
            self.runtime.request_quit();
        }
        self.runtime.is_quitting()
    }

    /// How long to wait before the next `run`: until CEF's work is due, at most 33 ms
    /// (`pump_schedule.rs`), and soon while pages or windows are still being closed.
    fn next_wait(&self) -> std::time::Duration {
        // Only the Mac runs CEF with an external pump, which says when its work is due; elsewhere
        // CEF's work is looked for every 10 ms, and sooner while an answer of a page is waited for
        // (`pump_schedule::rest`).
        if !cfg!(target_os = "macos") {
            return std::time::Duration::from_millis(10);
        }
        let state = &self.runtime.0;
        let closing = !state.retired.borrow().is_empty()
            || !state.retired_extensions.borrow().is_empty()
            || self.runtime.is_quitting();
        let wait = super::pump_schedule::wait(std::time::Instant::now());
        if closing {
            wait.min(std::time::Duration::from_millis(10))
        } else {
            wait
        }
    }

    /// Rests until the next `run` (`pump_schedule.rs`). `timer` makes what waits for a time.
    pub async fn rest<T: Future + Unpin>(&self, timer: impl Fn(Duration) -> T) {
        super::pump_schedule::rest(self.next_wait(), timer).await;
    }

    /// Pump CEF on the main thread between application updates.
    pub fn run(&self) {
        let state = &self.runtime.0;
        if state.stopped.get() {
            return;
        }
        if self.runtime.is_quitting() {
            crate::extensions::close_strays();
        }
        let mut retired = state.retired.take();
        for batch in &mut retired {
            for page in &mut batch.pages {
                page.close();
            }
        }
        let mut extensions = state.retired_extensions.take();
        for (window, _) in &extensions {
            if window.is_closed() == 0 {
                window.close();
            }
        }
        super::pump_schedule::running();
        {
            // Timed by the watchdog: a native menu's own loop runs inside it (`diagnostics/watchdog.rs`).
            let _pump = crate::diagnostics::pump();
            cef::do_message_loop_work();
        }
        crate::diagnostics::tick();
        // Where the pointer is, for the pages that have a notch (`host/macos/chrome/notch.rs`).
        #[cfg(target_os = "macos")]
        crate::host::macos::chrome::poll_notches();
        super::task_watch::release_idle(Instant::now());
        extensions.retain(|(window, _)| window.is_closed() == 0);
        state.retired_extensions.borrow_mut().extend(extensions);
        retired.retain_mut(|batch| {
            batch.pages.retain(|page| !page.is_closed());
            !batch.pages.is_empty()
        });
        state.retired.borrow_mut().extend(retired);
    }

    /// Call between application updates, after all browser windows have been removed; `true`
    /// once the engine has shut down or been given up on. When Sid's pages have all closed, the
    /// engine still runs for `RUN_ON` before it shuts down, so Chromium finishes its own deletes.
    pub fn finish_shutdown(&self, timed_out: bool) -> bool {
        let state = &self.runtime.0;
        let drained = state.live_engines.get() == 0
            && state.retired.borrow().is_empty()
            && state.retired_extensions.borrow().is_empty();
        if drained {
            // No page uses them any more; Chromium lets their profiles go while the engine runs.
            drop(state.contexts.take());
        }
        let turn = self.run_on.turn(drained, timed_out, Instant::now());
        if turn == Turn::Wait {
            return false;
        }
        // The task manager's observer goes while the engine still runs: letting go reaches
        // Chromium's task manager, which `CefShutdown` frees.
        super::task_watch::release();
        if !state.stopped.replace(true) {
            if turn == Turn::ShutDown {
                // Its timer would otherwise read what the shutdown frees (`occlusion.rs`).
                #[cfg(target_os = "macos")]
                crate::host::macos::stop_occlusion_checker();
                cef::shutdown();
            } else {
                eprintln!("SID: Chromium did not close all pages before shutdown");
            }
        }
        #[cfg(target_os = "macos")]
        crate::host::macos::allow_quit();
        true
    }
}

#[cfg(test)]
mod tests;
