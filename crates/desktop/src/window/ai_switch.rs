//! The profile's AI switch: turned off, the agent panel, its run and the Full Agent close, and
//! nothing calls a model until it is on again.

use gpui::{Context, Window};

use super::BrowserWindow;

impl BrowserWindow {
    pub(super) fn close_ai_when_off(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.uses_ai() || self.kind.is_private() {
            return;
        }
        if self.sidebar.any_task() {
            self.stop_every_agent("Stopped: AI features are off for this profile.", cx);
        }
        if self.full_run.is_some() {
            self.finish_full_agent(Err("Stopped.".into()), window, cx);
        }
        if self.full_agent {
            self.show_browser(window, cx);
        }
        if self.sidebar.open {
            self.sidebar.set_open(false);
            cx.notify();
        }
    }
}
