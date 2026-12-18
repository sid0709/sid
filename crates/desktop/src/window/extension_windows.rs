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
        let number = window_number(window.window_handle().window_id().as_u64());
        let order: Vec<_> = self.tabs.iter().map(|tab| tab.id).collect();
        let active = self.tabs.active().map(|tab| tab.id);
        self.engine
            .publish_window_layout(number, &order, active, window.is_window_active());
    }
}

/// The number the engine knows a window by, above 0. A window id of GPUI's is a slot's version in
/// its high 32 bits and its index in the low ones; the index is what tells open windows apart (a
/// whole id does not fit the engine's `int`).
fn window_number(id: u64) -> i32 {
    i32::try_from(id & 0x7fff_ffff)
        .unwrap_or(0)
        .saturating_add(1)
}

#[cfg(test)]
mod tests {
    use super::window_number;

    #[test]
    fn a_window_id_of_gpui_becomes_a_small_positive_number() {
        // Version 1, index 0 and index 3: what GPUI gives its first windows.
        assert_eq!(window_number(1 << 32), 1);
        assert_eq!(window_number((1 << 32) | 3), 4);
        assert_eq!(window_number((7 << 32) | 3), 4);
        assert!(window_number(u64::MAX) > 0);
    }
}
