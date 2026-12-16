//! The window's tabs, there for an extension before its button runs. Chrome restores every tab of
//! a window as a page of its own, so an extension that takes a window's tabs (a tab saver) finds
//! them all; Sid makes a tab's page only when the tab is first opened, and an extension sees a tab
//! only while it has one. So a press on an extension's button first starts the pages of the
//! window's web tabs that have none (in the background, as a link opened in the background is),
//! and runs once they are there, or after `WAIT`. Each tab is started once: one whose page does
//! not come is not waited for again.

use std::{
    collections::{HashMap, HashSet},
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use browser_core::TabId;
use gpui::{Context, Window};

use crate::window::BrowserWindow;

/// The longest a press waits for the pages of the window's tabs.
const WAIT: Duration = Duration::from_secs(3);
/// The most tabs remembered as started.
const REMEMBERED: usize = 512;

#[derive(Default)]
struct Waits {
    /// A press waiting for pages, by window: the extension, and when it was pressed.
    presses: HashMap<u64, (String, Instant)>,
    /// Tabs whose page was started for an extension: never started again.
    started: HashSet<TabId>,
}

static WAITS: Mutex<Option<Waits>> = Mutex::new(None);

fn with_waits<T>(change: impl FnOnce(&mut Waits) -> T) -> T {
    let mut waits = WAITS.lock().unwrap_or_else(PoisonError::into_inner);
    change(waits.get_or_insert_with(Waits::default))
}

/// A web page: what an extension that takes a window's tabs is after.
fn is_web(address: &str) -> bool {
    let lower = address.trim_start().to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}

impl BrowserWindow {
    /// The window's web tabs that have no page yet.
    fn web_tabs_without_pages(&self) -> Vec<(TabId, String)> {
        self.tabs
            .iter()
            .filter(|tab| is_web(&tab.address) && !self.engine.has_page(tab.id))
            .map(|tab| (tab.id, tab.address.clone()))
            .collect()
    }

    /// Whether the press on extension `id` may run now. Tabs not started yet are started and the
    /// press waits for them (`run_waiting_press` runs it); tabs started before and still without a
    /// page are waited for only within `WAIT` of the press.
    pub(in crate::window) fn tabs_ready_for_extension(
        &mut self,
        id: &str,
        window: &Window,
    ) -> bool {
        if self.kind.is_private() || !engine_cef::chrome_style_active() {
            return true;
        }
        let number = window.window_handle().window_id().as_u64();
        let missing = self.web_tabs_without_pages();
        let (fresh, waiting) = with_waits(|waits| {
            let fresh: Vec<(TabId, String)> = missing
                .iter()
                .filter(|(tab, _)| !waits.started.contains(tab))
                .cloned()
                .collect();
            let waiting = waits
                .presses
                .get(&number)
                .is_some_and(|(_, pressed)| pressed.elapsed() < WAIT);
            (fresh, waiting)
        });
        if fresh.is_empty() && (!waiting || missing.is_empty()) {
            with_waits(|waits| waits.presses.remove(&number));
            return true;
        }
        for (tab, address) in &fresh {
            self.preload_link(*tab, address, window);
        }
        with_waits(|waits| {
            waits.started.extend(fresh.iter().map(|(tab, _)| *tab));
            if waits.started.len() > REMEMBERED {
                waits.started.clear();
            }
            waits
                .presses
                .entry(number)
                .or_insert_with(|| (id.to_owned(), Instant::now()));
        });
        false
    }

    /// On the window's tick: a press waiting for the pages of the window's tabs runs once they are
    /// there, or once it has waited `WAIT`.
    pub(in crate::window) fn run_waiting_press(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let number = window.window_handle().window_id().as_u64();
        let Some((id, _)) = with_waits(|waits| waits.presses.get(&number).cloned()) else {
            return;
        };
        if self.tabs_ready_for_extension(&id, window) {
            // The extension is told of the pages before its button runs.
            self.publish_window_layout(window);
            self.press_extension_now(id, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_web;

    #[test]
    fn only_web_pages_are_started_for_an_extension() {
        assert!(is_web("https://example.com/a"));
        assert!(is_web("HTTP://example.com"));
        assert!(!is_web("about:blank"));
        assert!(!is_web("chrome://extensions"));
        assert!(!is_web("sid://settings"));
    }
}
