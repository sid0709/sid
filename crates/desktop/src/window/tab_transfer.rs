use std::io;

use browser_core::{TabId, Tabs};
use engine_cef::Viewport;
use gpui::{Context, Window};
use raw_window_handle::HasWindowHandle as _;

use super::BrowserWindow;
use crate::app;

impl BrowserWindow {
    pub(crate) fn move_tab_to_window(
        &mut self,
        id: TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) else {
            return;
        };
        let mut tabs = Tabs::default();
        let target_id = tabs.receive(tab);
        self.close_popup(window, cx);
        let result = self.transfer_tab(id, target_id, tabs, cx);
        if let Err(error) = result {
            self.context_error("Could not move the tab", &error.to_string(), window, cx);
            return;
        }
        self.tabs.detach(id);
        self.ensure_tab(window, cx);
    }

    fn transfer_tab(
        &mut self,
        id: TabId,
        target_id: TabId,
        tabs: Tabs,
        cx: &mut Context<Self>,
    ) -> io::Result<()> {
        let sibling = self.engine.sibling_window();
        let target = app::open_transfer_window(self.kind, tabs, sibling, cx)?;
        target
            .update(cx, |browser, window, cx| {
                let viewport = Viewport {
                    x: 0,
                    y: 0,
                    width: 1,
                    height: 1,
                    scale: window.scale_factor(),
                };
                let result = window
                    .window_handle()
                    .map_err(|error| io::Error::other(error.to_string()))
                    .and_then(|parent| {
                        self.engine
                            .move_page(id, &mut browser.engine, target_id, parent, viewport)
                    });
                if result.is_ok() {
                    browser.selection_changed(window, cx);
                    window.activate_window();
                } else {
                    browser.prepare_to_close(false);
                    window.remove_window();
                }
                result
            })
            .map_err(io::Error::other)?
    }
}
