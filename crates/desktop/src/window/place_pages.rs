//! Which page stands where in the window: the page of the tab in front, with the other one of a
//! split view, or a link's preview in their place, or none where the window draws what is there
//! itself (the start page, Settings, the Full Agent, the lock). The pages of runs that are not in
//! front are parked out of sight, where they are still laid out and painted.

use browser_core::TabId;
use gpui::{Context, SharedString, Window};
use raw_window_handle::HasWindowHandle;

use super::BrowserWindow;

impl BrowserWindow {
    /// The page that belongs in front: a link's preview, or the page of the tab in front, unless the
    /// window draws what is there itself.
    pub(super) fn page_in_front(&self) -> Option<TabId> {
        self.link_preview_page().map(|(page, _)| page).or_else(|| {
            self.tabs
                .active()
                .filter(|_| !self.stands_over_pages())
                .map(|tab| tab.id)
        })
    }

    /// Whether the window shows something of its own where the page of the tab in front would be.
    fn stands_over_pages(&self) -> bool {
        self.out_of_sight
            || self.full_agent
            || self.tab_overview.is_open()
            || self.private_lock.locked()
            || self.shows_native_page()
            || self.shows_renderer_exit_page()
    }

    /// Puts each page where it belongs now. Each tick does it, and a tick comes at once when another
    /// tab is picked and when a frame was drawn without the page that belongs in it (`bell.rs`).
    pub(super) fn place_pages(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A link's preview over the page is shown in place of the pages behind it.
        let previewing = self.show_link_preview(window, cx);
        let hide_primary = previewing || self.stands_over_pages();
        // The corner each page of a split view gives up for its chip goes to the engine before the
        // pages are placed, so that the page's cut and where it is drawn stay in step.
        #[cfg(target_os = "macos")]
        self.engine.set_notches(&self.viewport.notches());
        let shown = [
            self.page_in_front(),
            self.visible_split_partner()
                .filter(|_| !self.private_lock.locked() && !previewing && !self.out_of_sight),
        ];
        self.park_scheduled(window, &shown);
        self.park_parallel_runs(window, &shown);
        self.park_agent_runs(window, &shown);
        if previewing {
            // The preview's page is the page in front (`show_link_preview`).
        } else if hide_primary {
            if self.engine.has_active_page() {
                self.engine.focus(false);
                self.engine.hide_active();
            }
        } else if let (Some(viewport), Some(tab), Ok(parent)) = (
            // The last frame may not have drawn this tab, as after a split view: its page takes the
            // whole area then, until the next frame says where it goes (`follow_layout.rs`).
            self.tabs
                .active()
                .and_then(|tab| self.viewport.bounds_for(tab.id))
                .or_else(|| self.viewport.page_area()),
            self.tabs.active(),
            HasWindowHandle::window_handle(window),
        ) {
            let error = match self.engine.show(tab.id, &tab.address, parent, viewport) {
                Ok(changed) => {
                    if changed {
                        self.apply_tab_mute(tab.id);
                        self.engine.focus(self.page_focus.is_focused(window));
                    }
                    None
                }
                Err(error) => Some(SharedString::from(error.to_string())),
            };
            #[cfg(any(target_os = "macos", target_os = "windows"))]
            {
                self.engine.set_overlay(self.viewport.overlay());
                self.engine.set_card(self.viewport.card());
            }
            if self.error != error {
                self.error = error;
                cx.notify();
            }
        }
        self.sync_split(window);
        #[cfg(target_os = "windows")]
        self.engine.settle_pages();
        self.sync_devtools(window, cx);
        // An extension's side panel goes over the column the last layout drew for it.
        let panel = self.viewport.extension_panel_bounds().filter(|_| {
            !self.private_lock.locked() && !self.full_agent && !self.tab_overview.is_open()
        });
        self.engine.place_extension_panel(panel);
        // The pages of runs that are not in front keep painting out of sight; a page that is
        // shown again left the background when it was shown.
        let agent_pages = self.sidebar.run_pages();
        let runs = &self.runs;
        self.engine.retain_background(|tab| {
            runs.owns(tab) || agent_pages.contains(&tab) || self.sidebar.research_owns(tab)
        });
        #[cfg(target_os = "windows")]
        self.cast_shades(window);
    }
}
