//! What the preview's page tells the window. It is no tab, so what would change a tab changes
//! the preview instead, and is kept for its tab if the preview is kept.

use browser_core::{BrowserShortcut, EngineEvent, LinkTarget};
use gpui::{Context, Window};

use super::BrowserWindow;

impl BrowserWindow {
    /// Takes the events of the preview's page that are the preview's own. Returns the others,
    /// which the window handles as it does any page's.
    pub(in crate::window) fn link_preview_event(
        &mut self,
        event: EngineEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<EngineEvent> {
        let Some(preview) = self.link_preview.as_mut() else {
            return Some(event);
        };
        let page = preview.page;
        match event {
            EngineEvent::Address(id, address) if id == page => {
                preview.address = address;
                cx.notify();
            }
            EngineEvent::Title(id, title) if id == page => {
                preview.title = title;
                cx.notify();
            }
            EngineEvent::Navigation(id, navigation) if id == page => {
                preview.navigation = navigation;
                cx.notify();
            }
            // Kept under the page's id, where its tab finds it if the preview is kept.
            EngineEvent::Favicon { tab, address, png } if tab == page => {
                if self.favicons.update(tab, address, &png, window) {
                    cx.notify();
                }
            }
            // A link the page opens in a tab of its own: a tab after the tab the preview was
            // opened from, and the preview is done.
            EngineEvent::OpenTab(id, address) if id == page => {
                let from = preview.from;
                self.close_link_preview(window, cx);
                self.open_link(from, address, LinkTarget::Foreground, window, cx);
            }
            // A link opened with ⌘ or a middle click: as from the tab the preview is over.
            EngineEvent::OpenLink(id, address, target) if id == page => {
                let from = preview.from;
                if target != LinkTarget::Background {
                    self.close_link_preview(window, cx);
                }
                self.open_link(from, address, target, window, cx);
            }
            // The preview has the page's keys: ⌘W and Escape close it; the others are the tab's
            // behind it, and wait until it is closed.
            EngineEvent::Shortcut(id, shortcut) if id == page => {
                if matches!(shortcut, BrowserShortcut::CloseTab | BrowserShortcut::Stop) {
                    self.close_link_preview(window, cx);
                }
            }
            event => return Some(event),
        }
        None
    }
}
