//! Popups a page opens, kept as tabs that still reach their opener (sign-in and payment
//! windows). browser-core hands out their tab ids ahead; the engine makes the page.

use browser_core::{EngineEvent, NavigationCommand};
use gpui::{Context, Window};

use super::BrowserWindow;

impl BrowserWindow {
    /// Keeps the engine supplied with tab ids for popups its pages may open.
    pub(super) fn reserve_popup_ids(&mut self) {
        while self.engine.wants_popup_id() {
            let id = self.tabs.reserve_id();
            self.engine.give_popup_id(id);
        }
    }

    /// A popup a page opened: its tab goes right after the opener's.
    ///
    /// One an agent's run opened as a window of its own is the run's next tab: such a window tells
    /// its opener what came of it and closes itself, and the run is back in the opener's tab then.
    /// Loaded in the opener's place it has nobody to tell, and stays blank: the sign-in of a site
    /// ended so at `accounts.google.com/gsi/transform` on 2026-12-23. Any other page a run's page
    /// opens is loaded in the run's own tab.
    pub(super) fn adopt_popup(
        &mut self,
        popup: EngineEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let EngineEvent::PopupOpened {
            opener,
            tab,
            address,
            background,
            is_window,
        } = popup
        else {
            return;
        };
        if !self.tabs.iter().any(|tab| tab.id == opener) {
            self.engine.refuse_popup(tab);
            return;
        }
        if self.parallel_popup(opener, Some(tab), &address)
            || self.scheduled_popup(opener, Some(tab), &address)
        {
            return;
        }
        let of_run = is_window && self.sidebar.opened_window(opener);
        // A run's page, in front or out of sight, goes where its popup would have.
        if !of_run && self.sidebar.follows_popup(opener) {
            self.engine.refuse_popup(tab);
            if let Some(address) = browser_core::web_address(&address) {
                self.engine
                    .command(opener, NavigationCommand::Load(address));
            }
            return;
        }
        // Where the person looks at another page, the run's window opens behind it.
        let in_front = self.tabs.active().is_some_and(|tab| tab.id == opener);
        let background = background || (of_run && !in_front);
        if !self
            .tabs
            .adopt_popup(tab, opener, address.clone(), background)
        {
            self.engine.refuse_popup(tab);
            return;
        }
        if of_run {
            self.sidebar.run_goes_to_window(opener, tab, &mut self.tabs);
        }
        if background {
            self.preload_link(tab, &address, window);
        }
        self.selection_changed(window, cx);
    }
}
