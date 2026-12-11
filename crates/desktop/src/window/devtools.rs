//! Developer Tools for the page in front: opened beside it with ⌥⌘I, ⌥⌘J, ⌥⌘C (F12 and
//! Ctrl+Shift+I elsewhere), from View > Developer and from Inspect in the page's menu, and kept
//! where the window made room for them. The layout is `viewport/devtools.rs`; the tools
//! themselves are the engine's.

use std::io;

use browser_core::TabId;
use engine_cef::{DevToolsPanel, Engine};
use gpui::{Context, Window};

use super::BrowserWindow;
use crate::viewport::ViewportState;

impl BrowserWindow {
    /// The tab whose page Developer Tools would be for: the one in front, once it has a page.
    fn devtools_tab(&self) -> Option<TabId> {
        self.tabs
            .active()
            .filter(|tab| !self.full_agent && self.engine.has_page(tab.id))
            .map(|tab| tab.id)
    }

    /// ⌥⌘I: Developer Tools beside the page in front, or none.
    pub(crate) fn toggle_devtools(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.devtools_tab() else {
            return;
        };
        if self.engine.devtools_open(id) {
            self.close_devtools(id, cx);
        } else {
            let opened = self.engine.open_devtools(id, DevToolsPanel::Elements);
            self.devtools_opened(opened, window, cx);
        }
    }

    /// ⌥⌘J: Developer Tools on their console.
    pub(crate) fn show_console(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.devtools_tab() {
            let opened = self.engine.open_devtools(id, DevToolsPanel::Console);
            self.devtools_opened(opened, window, cx);
        }
    }

    /// ⌥⌘C: Developer Tools with their switch for picking an element out of the page on.
    pub(crate) fn pick_page_element(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(id) = self.devtools_tab() {
            let opened = self.engine.inspect_elements(id);
            self.devtools_opened(opened, window, cx);
        }
    }

    /// Inspect in the page's menu: Developer Tools with the element at (`x`, `y`) of the page
    /// selected.
    pub(crate) fn inspect_at(
        &mut self,
        id: TabId,
        x: i32,
        y: i32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opened = self.engine.inspect(id, x, y);
        self.devtools_opened(opened, window, cx);
    }

    fn devtools_opened(
        &mut self,
        opened: io::Result<()>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match opened {
            Ok(()) => cx.notify(),
            Err(error) => self.context_error(
                "Could not open Developer Tools",
                &error.to_string(),
                window,
                cx,
            ),
        }
    }

    fn close_devtools(&mut self, id: TabId, cx: &mut Context<Self>) {
        self.engine.close_devtools(id);
        // The page has the keyboard again, and the room the tools had.
        self.engine.focus(true);
        cx.notify();
    }

    /// Puts the front tab's tools where the last layout made room for them, as often as the
    /// page is shown. A front-end that could not be started is told to the person once and given
    /// up.
    pub(super) fn sync_devtools(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !Engine::devtools_docked() {
            return;
        }
        let Some(id) = self.tabs.active().map(|tab| tab.id) else {
            return;
        };
        let bounds = ViewportState::docked_tab(self)
            .filter(|docked| *docked == id && !self.tab_overview.is_open())
            .and_then(|_| self.viewport.devtools_bounds());
        let placed = self.engine.place_devtools(id, bounds);
        if placed.is_err() {
            self.devtools_opened(placed, window, cx);
        }
    }
}
