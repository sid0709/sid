//! The tab overview, as in Safari: every tab of the window as a card with a picture of its page,
//! over the whole window. Closing two fingers on the trackpad opens it (macOS), as do ⇧⌘\ and View
//! > Show All Tabs; a card, or Return, goes to its tab, and Escape, Close or opening the fingers
//! goes back to the tab in front. A card's × closes its tab.
//!
//! A pinch on a page that is zoomed in is the page's, which zooms out with it: the page bridge says
//! when a page's pinch zoom changes (`PageEvent::Zoom`), and such a pinch never opens the overview.

mod layout;
#[cfg(target_os = "macos")]
mod macos;
mod pinch;
mod view;

use std::{collections::HashMap, time::Instant};

use browser_core::TabId;
use gpui::{Context, FocusHandle, Window};

use super::BrowserWindow;

/// What a window keeps for its tab overview.
#[derive(Default)]
pub(crate) struct TabOverview {
    open: bool,
    /// Where the keys go while the overview is up.
    focus: Option<FocusHandle>,
    /// The card the keys picked; the tab in front when the overview opened.
    picked: Option<TabId>,
    /// Each page's last word on its pinch zoom: zoomed in or not, and when it said so.
    zoom: HashMap<TabId, (bool, Instant)>,
}

impl TabOverview {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }
}

impl BrowserWindow {
    pub(crate) fn toggle_tab_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab_overview.open {
            self.close_tab_overview(None, window, cx);
        } else {
            self.open_tab_overview(window, cx);
        }
    }

    pub(super) fn open_tab_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tab_overview.open
            || self.full_agent
            || self.private_lock.locked()
            || self.web_app.is_some()
        {
            return;
        }
        let Some(active) = self.tabs.active().map(|tab| tab.id) else {
            return;
        };
        // The page in front is pictured as it is now, when it can be.
        self.capture_tab_preview(active, window, cx);
        self.dismiss_popup();
        self.hide_tab_preview(cx);
        self.tab_overview.picked = Some(active);
        self.tab_overview.open = true;
        self.engine.focus(false);
        let focus = self
            .tab_overview
            .focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone();
        window.focus(&focus);
        window.refresh();
        cx.notify();
    }

    /// Leaves the overview for `tab`, or for the tab in front.
    pub(super) fn close_tab_overview(
        &mut self,
        tab: Option<TabId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.tab_overview.open {
            return;
        }
        self.tab_overview.open = false;
        if let Some(tab) = tab
            && self.tabs.activate(tab)
        {
            self.selection_changed(window, cx);
        }
        window.focus(&self.page_focus);
        window.refresh();
        cx.notify();
    }

    /// Moves the keys' pick `by` cards along the strip's order, staying within it.
    pub(super) fn pick_in_overview(&mut self, by: isize, cx: &mut Context<Self>) {
        let order = self.tabs.strip_order();
        if order.is_empty() {
            return;
        }
        let at = self
            .tab_overview
            .picked
            .and_then(|picked| order.iter().position(|id| *id == picked))
            .unwrap_or(0) as isize;
        let next = (at + by).clamp(0, order.len() as isize - 1) as usize;
        self.tab_overview.picked = Some(order[next]);
        cx.notify();
    }

    /// A page said whether it is pinch-zoomed in.
    pub(super) fn page_zoomed(&mut self, tab: TabId, zoomed: bool) {
        self.tab_overview.zoom.insert(tab, (zoomed, Instant::now()));
    }

    /// A tab closed: what the overview kept of it goes.
    pub(super) fn forget_tab_overview(&mut self, tab: TabId) {
        self.tab_overview.zoom.remove(&tab);
        if self.tab_overview.picked == Some(tab) {
            self.tab_overview.picked = None;
        }
    }

    /// Every poll: the trackpad's pinches over this window (macOS).
    pub(super) fn poll_tab_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_os = "macos")]
        {
            macos::install();
            for gesture in macos::take(window) {
                match gesture {
                    pinch::Gesture::In { began } => {
                        let zoom = self
                            .tabs
                            .active()
                            .and_then(|tab| self.tab_overview.zoom.get(&tab.id).copied());
                        if !pinch::page_takes(zoom, began) {
                            self.open_tab_overview(window, cx);
                        }
                    }
                    pinch::Gesture::Out => self.close_tab_overview(None, window, cx),
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (window, cx);
    }
}
