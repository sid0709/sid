use std::io;

use browser_core::TabId;
use raw_window_handle::WindowHandle;

use crate::Viewport;

use super::Engine;

impl Engine {
    pub fn show_secondary(
        &mut self,
        id: TabId,
        address: &str,
        parent: WindowHandle<'_>,
        viewport: Viewport,
    ) -> io::Result<bool> {
        let changed = self.secondary != Some(id);
        if changed {
            self.hide_secondary();
        }
        if self.ensure_page(id, address, parent, viewport)?
            && changed
            && let Some(page) = self.pages.get(&id)
        {
            self.background.remove(&id);
            page.set_foreground(true);
            self.secondary = Some(id);
            return Ok(true);
        }
        Ok(false)
    }

    pub fn hide_secondary(&mut self) {
        if let Some(id) = self.secondary.take()
            && self.active != Some(id)
            && let Some(page) = self.pages.get(&id)
        {
            page.set_foreground(false);
        }
    }

    #[cfg(any(target_os = "macos", target_os = "windows"))]
    pub fn set_secondary_overlay(&mut self, overlay: Option<crate::OverlayRect>) {
        if let Some(page) = self.secondary.and_then(|id| self.pages.get_mut(&id)) {
            page.set_overlay(overlay);
        }
    }
}

#[cfg(target_os = "linux")]
impl Engine {
    pub(crate) fn visible_page(&self, id: TabId) -> Option<&crate::page::Page> {
        (self.active == Some(id) || self.secondary == Some(id))
            .then(|| self.pages.get(&id))
            .flatten()
    }

    pub fn focus_visible_page(&self, id: TabId) {
        if let Some(page) = self.visible_page(id) {
            page.focus(true);
        }
    }
}
