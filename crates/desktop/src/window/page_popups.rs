//! Popups a page opens, kept as tabs that still reach their opener (sign-in and payment
//! windows). browser-core hands out their tab ids ahead; the engine makes the page.

use browser_core::{NavigationCommand, TabId};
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

    /// A popup the page `opener` opened: its tab goes right after the opener's. An agent run
    /// that follows popups keeps working in its own tab, as before.
    pub(super) fn adopt_popup(
        &mut self,
        opener: TabId,
        tab: TabId,
        address: String,
        background: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.tabs.iter().any(|tab| tab.id == opener) {
            self.engine.refuse_popup(tab);
            return;
        }
        if self.parallel_popup(opener, Some(tab), &address)
            || self.scheduled_popup(opener, Some(tab), &address)
        {
            return;
        }
        // A run's page, in front or out of sight, goes where its popup would have.
        let followed = self.sidebar.follows_popup(opener)
            || self
                .full_run
                .as_ref()
                .is_some_and(|run| run.follows_popup(opener));
        if followed {
            self.engine.refuse_popup(tab);
            if let Some(address) = browser_core::web_address(&address) {
                self.engine
                    .command(opener, NavigationCommand::Load(address));
            }
            return;
        }
        if !self
            .tabs
            .adopt_popup(tab, opener, address.clone(), background)
        {
            self.engine.refuse_popup(tab);
            return;
        }
        if background {
            self.preload_link(tab, &address, window);
        }
        self.selection_changed(window, cx);
    }
}
