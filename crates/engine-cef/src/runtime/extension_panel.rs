//! An extension's side panel, beside the page (`extensions/side_panel.rs`): opened from the
//! extension's button, kept over the column the window draws for it, and following the tab in
//! front.

use std::io;

use super::Engine;
use crate::Viewport;

impl Engine {
    /// Opens the side panel of the extension `id`, or closes it when it is the one open. The panel
    /// is out of sight until the window says where it goes (`place_extension_panel`).
    pub fn toggle_extension_panel(
        &mut self,
        id: &str,
        parent: raw_window_handle::WindowHandle<'_>,
    ) -> io::Result<bool> {
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (id, parent);
            Err(io::Error::other(
                "Side panels of extensions are not available on this system yet.",
            ))
        }
        #[cfg(target_os = "macos")]
        {
            if self.extension_panel_id().as_deref() == Some(id) {
                self.close_extension_panel();
                return Ok(false);
            }
            if self.guest || !crate::runtime_style::chrome() {
                return Err(io::Error::other(
                    "Side panels need pages of Chrome style, in a regular window.",
                ));
            }
            let extension = self
                .installed_extensions()
                .into_iter()
                .find(|extension| extension.id == id && extension.enabled)
                .ok_or_else(|| io::Error::other("That extension is not on."))?;
            let address = extension
                .side_panel
                .as_deref()
                .and_then(|page| crate::extensions::popup_address(id, page))
                .ok_or_else(|| io::Error::other("That extension has no side panel."))?;
            if !self.context_ready()? {
                return Err(io::Error::other(
                    "This profile is still starting. Try again in a moment.",
                ));
            }
            let mut context = self
                .context
                .clone()
                .ok_or_else(|| io::Error::other("This profile is not ready."))?;
            self.close_extension_panel();
            let owner = self.active_browser_id();
            let panel =
                crate::extensions::ExtensionPanel::open(parent, id, &address, &mut context, owner)?;
            *self.extension_panel.borrow_mut() = Some(panel);
            Ok(true)
        }
    }

    /// The extension whose side panel is open.
    pub fn extension_panel_id(&self) -> Option<String> {
        #[cfg(target_os = "macos")]
        {
            self.extension_panel
                .borrow()
                .as_ref()
                .map(|panel| panel.extension().to_owned())
        }
        #[cfg(not(target_os = "macos"))]
        {
            None
        }
    }

    /// Puts the side panel over the column the window drew for it, or out of sight.
    pub fn place_extension_panel(&self, bounds: Option<Viewport>) {
        #[cfg(target_os = "macos")]
        if let Some(panel) = self.extension_panel.borrow().as_ref() {
            panel.place(bounds);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = bounds;
    }

    pub fn close_extension_panel(&self) {
        #[cfg(target_os = "macos")]
        if let Some(panel) = self.extension_panel.borrow_mut().take() {
            panel.close();
        }
    }

    /// Keeps the side panel's "current window" on the page in front, and closes a panel whose
    /// page closed it: called every turn.
    pub(super) fn watch_extension_panel(&self) {
        #[cfg(target_os = "macos")]
        {
            let owner = self.active_browser_id();
            let closing = self.extension_panel.borrow().as_ref().is_some_and(|panel| {
                panel.set_owner(owner);
                !panel.tick()
            });
            if closing {
                self.close_extension_panel();
            }
        }
    }
}
