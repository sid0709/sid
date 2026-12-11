//! The pages of the agent's runs that are not in front. A run of an agent panel chat, or the Full
//! Agent's mission, goes on in its own tab whatever tab the person looks at. Its page is parked out
//! of the window, where it is still laid out and painted, until it is shown again.

use browser_core::{NEW_TAB, TabId};
use engine_cef::Viewport;
use gpui::Window;
use raw_window_handle::HasWindowHandle;

use super::BrowserWindow;

impl BrowserWindow {
    /// Where a parked page is laid out: as large as the page area.
    fn parking_viewport(&self, window: &Window) -> Viewport {
        self.viewport.bounds().unwrap_or_else(|| {
            let size = window.viewport_size();
            Viewport {
                x: 0,
                y: 0,
                width: (size.width.to_f64() as i32).max(1),
                height: (size.height.to_f64() as i32).max(1),
                scale: window.scale_factor(),
            }
        })
    }

    /// Parks the page of each run of the agent panel's chats that is not shown. A run whose page
    /// cannot be parked is stopped, and its chat says why.
    pub(super) fn park_agent_runs(&mut self, window: &Window, shown: &[Option<TabId>]) {
        let pages: Vec<TabId> = self
            .sidebar
            .run_pages()
            .into_iter()
            .filter(|tab| !shown.contains(&Some(*tab)))
            .collect();
        if pages.is_empty() {
            return;
        }
        let Ok(parent) = HasWindowHandle::window_handle(window) else {
            return;
        };
        let viewport = self.parking_viewport(window);
        for id in pages {
            let Some(address) = self
                .tabs
                .iter()
                .find(|tab| tab.id == id)
                .map(|tab| tab.address.clone())
            else {
                continue;
            };
            // A start page no run has loaded yet has no page to park.
            if address == NEW_TAB && !self.engine.has_page(id) {
                continue;
            }
            if let Err(error) = self
                .engine
                .prepare_background(id, &address, parent, viewport)
            {
                self.sidebar.stop_run_on_page(
                    id,
                    &mut self.engine,
                    &mut self.tabs,
                    &error.to_string(),
                );
            }
        }
    }

    /// Parks the Full Agent mission's page when it is not shown: behind the Full Agent, or while
    /// the person is in another tab. What went wrong, when it could not be.
    pub(super) fn park_full_run(
        &mut self,
        window: &Window,
        shown: &[Option<TabId>],
    ) -> Option<String> {
        let id = self
            .full_run
            .as_ref()
            .map(|run| run.tab)
            .filter(|tab| !shown.contains(&Some(*tab)))?;
        let address = self.tabs.iter().find(|tab| tab.id == id)?.address.clone();
        if address == NEW_TAB && !self.engine.has_page(id) {
            return None;
        }
        let parent = HasWindowHandle::window_handle(window).ok()?;
        let viewport = self.parking_viewport(window);
        self.engine
            .prepare_background(id, &address, parent, viewport)
            .err()
            .map(|error| error.to_string())
    }
}
