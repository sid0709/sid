use browser_core::TabId;

use crate::Viewport;

use super::Engine;

impl Engine {
    /// Puts a page that is on show (the page in front, or the other page of a split view) where
    /// the window's layout has just drawn it. The window calls this right after it draws, so
    /// that the page keeps up with the window while it is resized, instead of following it a
    /// moment later. A page that is not on show is left where it is.
    pub fn follow_layout(&mut self, id: TabId, viewport: Viewport) {
        if self.active != Some(id) && self.secondary != Some(id) {
            return;
        }
        if self.background.contains(&id) {
            return;
        }
        if let Some(page) = self.pages.get_mut(&id) {
            page.resize(viewport);
        }
    }

    /// The pages on show: the page in front, and the other page of a split view.
    pub fn shown_pages(&self) -> [Option<TabId>; 2] {
        [self.active, self.secondary]
    }

    /// Has the windows of the pages stand as Sid put them last. Chromium shows such a window itself
    /// at times (a page that brings itself to the front), and tells nobody: a page Sid had hidden
    /// then stood over the one of the tab in front.
    #[cfg(target_os = "windows")]
    pub fn settle_pages(&self) {
        for page in self.pages.values() {
            page.settle();
        }
    }
}
