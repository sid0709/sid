use std::rc::Rc;

use cef::ImplWindow as _;

use super::{Runtime, context::ContextGroup};
use crate::page::Page;

pub(super) struct ClosingPages {
    pages: Vec<Page>,
    _group: Rc<ContextGroup>,
}

pub struct MessagePump {
    runtime: Runtime,
}

impl Runtime {
    pub fn message_pump(&self) -> MessagePump {
        MessagePump {
            runtime: self.clone(),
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
    pub fn next_wait(&self) -> std::time::Duration {
        // Only the Mac runs CEF with an external pump, which says when its work is due; elsewhere
        // CEF's work is looked for every 10 ms, as before.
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
        cef::do_message_loop_work();
        extensions.retain(|(window, _)| window.is_closed() == 0);
        state.retired_extensions.borrow_mut().extend(extensions);
        retired.retain_mut(|batch| {
            batch.pages.retain(|page| !page.is_closed());
            !batch.pages.is_empty()
        });
        state.retired.borrow_mut().extend(retired);
    }

    /// Call between application updates, after all browser windows have been removed.
    pub fn finish_shutdown(&self, timed_out: bool) -> bool {
        let state = &self.runtime.0;
        let drained = state.live_engines.get() == 0
            && state.retired.borrow().is_empty()
            && state.retired_extensions.borrow().is_empty();
        if !drained && !timed_out {
            return false;
        }
        if !state.stopped.replace(true) {
            if drained {
                drop(state.contexts.take());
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
