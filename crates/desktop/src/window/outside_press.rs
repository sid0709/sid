//! A press on the page closes the panels that close when the window is pressed outside them.
//!
//! The window hears a press on its own parts, and each panel takes that from there. A page has a
//! view of its own on the Mac, a window over Sid's, and one inside Sid's on Windows, and the
//! window hears nothing of a press in it; what it can tell is that the page's window has the
//! keyboard, when it did not a moment before.

use gpui::{Context, Window};

use super::BrowserWindow;

impl BrowserWindow {
    pub(super) fn close_panel_for_page_press(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let has_keyboard = self.engine.page_has_keyboard();
        let pressed = has_keyboard && !self.page_had_keyboard;
        self.page_had_keyboard = has_keyboard;
        // On Windows the page's window takes the keyboard without Sid's focus going with it: the
        // focus follows, so that the next press on a field of Sid's is a new one.
        #[cfg(target_os = "windows")]
        if pressed {
            window.focus(&self.page_focus);
        }
        if pressed
            && self
                .popup
                .is_some_and(|popup| popup.closes_on_outside_press())
        {
            self.close_popup(window, cx);
        }
    }
}
