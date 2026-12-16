//! The window's tabs, there for an extension before its button runs. Chrome restores every tab of
//! a window as a page of its own, so an extension that takes a window's tabs (a tab saver) finds
//! them all; Sid makes a tab's page only when the tab is first opened, and an extension sees a tab
//! only while it has one. So a press on an extension's button first starts the pages of the
//! window's tabs that have none (in the background, as a link opened in the background is), and
//! runs once they are there, or after `WAIT`.

use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use browser_core::{NEW_TAB, TabId};
use gpui::{Context, Window};

use crate::window::BrowserWindow;

/// The longest a press waits for the pages of the window's tabs.
const WAIT: Duration = Duration::from_secs(3);

/// Tabs whose page could not be made (an address Sid does not load): a press does not wait for
/// them again.
static UNLOADABLE: Mutex<Vec<TabId>> = Mutex::new(Vec::new());

/// A press waiting for pages, by window: the extension, and when it was pressed.
static WAITING: Mutex<Option<HashMap<u64, (String, Instant)>>> = Mutex::new(None);

fn with_waiting<T>(change: impl FnOnce(&mut HashMap<u64, (String, Instant)>) -> T) -> T {
    let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
    change(waiting.get_or_insert_with(HashMap::new))
}

impl BrowserWindow {
    /// The window's tabs that could have a page and have none yet: not the start page (Sid draws
    /// it), not a tab whose page cannot be made.
    fn tabs_without_pages(&self) -> Vec<(TabId, String)> {
        self.tabs
            .iter()
            .filter(|tab| tab.address != NEW_TAB && !self.engine.has_page(tab.id))
            .filter(|tab| {
                !UNLOADABLE
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .contains(&tab.id)
            })
            .map(|tab| (tab.id, tab.address.clone()))
            .collect()
    }

    /// Whether the press on extension `id` may run now: every tab of the window has its page. When
    /// some have none, their pages are started and the press waits (`run_waiting_press`).
    pub(in crate::window) fn tabs_ready_for_extension(
        &mut self,
        id: &str,
        window: &Window,
    ) -> bool {
        let number = window.window_handle().window_id().as_u64();
        if self.kind.is_private() || !engine_cef::chrome_style_active() {
            return true;
        }
        let missing = self.tabs_without_pages();
        if missing.is_empty() {
            with_waiting(|waiting| waiting.remove(&number));
            return true;
        }
        let started = with_waiting(|waiting| {
            waiting
                .entry(number)
                .or_insert_with(|| (id.to_owned(), Instant::now()))
                .1
        });
        if started.elapsed() >= WAIT {
            with_waiting(|waiting| waiting.remove(&number));
            return true;
        }
        for (tab, address) in missing {
            if !self.preload_link(tab, &address, window) {
                let mut unloadable = UNLOADABLE.lock().unwrap_or_else(PoisonError::into_inner);
                unloadable.push(tab);
                let excess = unloadable.len().saturating_sub(256);
                unloadable.drain(..excess);
            }
        }
        false
    }

    /// On the window's tick: a press waiting for the pages of the window's tabs runs once they are
    /// there (their pages are asked for again, which finishes those still being made).
    pub(in crate::window) fn run_waiting_press(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let number = window.window_handle().window_id().as_u64();
        let Some((id, _)) = with_waiting(|waiting| waiting.get(&number).cloned()) else {
            return;
        };
        if self.tabs_ready_for_extension(&id, window) {
            // The extension is told of the pages before its button runs.
            self.publish_window_layout(window);
            self.press_extension(id, window, cx);
        }
    }
}
