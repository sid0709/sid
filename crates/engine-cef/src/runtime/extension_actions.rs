//! What the window asks of Sid's own build of CEF about extension buttons: their badge, title and
//! icon for the page in front, and what pressing one does (`crate::sid_engine::actions`). On stock
//! CEF none of it is available and every answer says so, so the toolbar keeps its manifest-only
//! buttons.

use browser_core::TabId;

use super::Engine;
use crate::sid_engine::actions::{self, ActionSnapshot, RunOutcome};

impl Engine {
    /// Whether this window's engine reports and runs extension buttons: Sid's own build of CEF, in
    /// a regular window (a private window has no extension buttons).
    pub fn has_extension_actions(&self) -> bool {
        !self.guest && actions::available()
    }

    /// A number that goes up whenever any extension changes its button; None where
    /// [`has_extension_actions`](Self::has_extension_actions) is false.
    pub fn extension_action_serial(&self) -> Option<i32> {
        if self.has_extension_actions() {
            actions::serial()
        } else {
            None
        }
    }

    /// Every extension's button as it is for tab `tab`'s page. None when the engine cannot say or
    /// the tab has no page yet.
    pub fn extension_actions(&self, tab: TabId) -> Option<ActionSnapshot> {
        if !self.has_extension_actions() {
            return None;
        }
        let page = self.pages.get(&tab).filter(|page| !page.is_closed())?;
        actions::snapshot(page.browser_id())
    }

    /// Presses extension `extension`'s button for tab `tab`'s page, as Chrome does: the extension
    /// gets `activeTab` on the page and, when it has no popup, `chrome.action.onClicked`.
    /// `ShowPopup` says the extension has a popup that Sid shows itself
    /// ([`open_extension_popup`](Self::open_extension_popup)).
    pub fn run_extension_action(&self, tab: TabId, extension: &str) -> RunOutcome {
        if !self.has_extension_actions() {
            return RunOutcome::Failed;
        }
        match self.pages.get(&tab).filter(|page| !page.is_closed()) {
            Some(page) => actions::run(page.browser_id(), extension),
            None => RunOutcome::Failed,
        }
    }

    /// The browser id of the page in front, which an extension's popup is attached to.
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub(super) fn active_browser_id(&self) -> Option<i32> {
        let page = self.pages.get(&self.active?)?;
        (!page.is_closed()).then(|| page.browser_id())
    }
}
