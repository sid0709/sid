//! This window as extensions see it: one normal window with its tabs in the order of its tab strip
//! (`engine_cef::Engine::publish_window_layout`), so that a tab saver finds all of them,
//! `currentWindow` is this window, and `tabs.onActivated` comes when the tab in front changes.
//! The tab strip stays this window's own; the engine is only told.

use gpui::Window;

use crate::window::BrowserWindow;

impl BrowserWindow {
    /// On the window's tick: tells the engine this window's tabs, the one in front and whether it
    /// has the focus (the engine is told only what changed).
    pub(in crate::window) fn publish_window_layout(&self, window: &Window) {
        if self.kind.is_private() {
            return;
        }
        let Ok(number) = i32::try_from(window.window_handle().window_id().as_u64()) else {
            return;
        };
        let order: Vec<_> = self.tabs.iter().map(|tab| tab.id).collect();
        let active = self.tabs.active().map(|tab| tab.id);
        self.engine
            .publish_window_layout(number, &order, active, window.is_window_active());
    }
}
