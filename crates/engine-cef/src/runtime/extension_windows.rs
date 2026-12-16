//! What a window tells Sid's own engine about itself for extensions
//! (`crate::sid_engine::windows`): its pages in its tab strip's order, the one in front, and
//! whether it has the focus. Told only when it changed.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

use browser_core::TabId;

use super::Engine;
use crate::sid_engine::windows;

/// What each window told last: its pages, the one in front, and its focus.
type Told = (Vec<i32>, i32, bool);

static TOLD: Mutex<Option<HashMap<i32, Told>>> = Mutex::new(None);

impl Engine {
    /// Tells the engine that the window `window` (above 0, the same number for as long as it is
    /// open) shows the tabs `order` in this order, `active` in front, and has the focus or not.
    pub fn publish_window_layout(
        &self,
        window: i32,
        order: &[TabId],
        active: Option<TabId>,
        focused: bool,
    ) {
        if self.guest || window <= 0 || !windows::available() {
            return;
        }
        let browser_id = |tab: &TabId| {
            self.pages
                .get(tab)
                .filter(|page| !page.is_closed())
                .map(|page| page.browser_id())
        };
        let pages: Vec<i32> = order.iter().filter_map(browser_id).collect();
        let front = active.as_ref().and_then(browser_id).unwrap_or(0);
        let now: Told = (pages, front, focused);
        let mut told = TOLD.lock().unwrap_or_else(PoisonError::into_inner);
        let told = told.get_or_insert_with(HashMap::new);
        if told.get(&window) == Some(&now) {
            return;
        }
        let told_now = windows::layout(window, &now.0, now.1, now.2);
        crate::diagnostics::line(
            "windows",
            &format!(
                "window {window}: {} pages told, one in front {}, focused {}, taken {told_now}",
                now.0.len(),
                now.1 != 0,
                now.2
            ),
        );
        if told_now {
            if now.0.is_empty() {
                told.remove(&window);
            } else {
                told.insert(window, now);
            }
        }
    }
}
