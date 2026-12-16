//! The pages of the agent's runs that are not in front. A run of an agent panel chat, the Full
//! Agent's mission among them, goes on in its own tab whatever tab the person looks at. Its page is
//! parked out of the window, where it is still laid out and painted, until it is shown again.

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

    /// Research sources and signed-in skill pages have reserved ids, with no entry in
    /// the person's tab strip. Give them the same rendering lifetime as a mission.
    pub(crate) fn prepare_research_page(&mut self, id: TabId, address: &str, window: &Window) {
        let Ok(parent) = HasWindowHandle::window_handle(window) else {
            return;
        };
        let viewport = self.parking_viewport(window);
        if let Err(error) = self.engine.prepare_background(id, address, parent, viewport) {
            eprintln!("Sid: could not load a research page: {error}");
        }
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
}
