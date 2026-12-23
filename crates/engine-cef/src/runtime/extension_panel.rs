//! An extension's side panel, beside the page (`extensions/side_panel.rs`): opened from the
//! extension's button, kept over the column the window draws for it, and following the tab in
//! front. A closed panel is kept out of sight for `KEEP`, as Chrome keeps its side panel's page,
//! so that opening it again shows it at once, as it was.

use std::io;

use super::Engine;
use crate::Viewport;

/// How long a closed panel's page is kept for opening again.
#[cfg(any(target_os = "macos", target_os = "windows"))]
const KEEP: std::time::Duration = std::time::Duration::from_secs(5 * 60);

impl Engine {
    /// Opens the side panel of the extension `id`, or closes it when it is the one open. The panel
    /// is out of sight until the window says where it goes (`place_extension_panel`).
    pub fn toggle_extension_panel(
        &mut self,
        id: &str,
        parent: raw_window_handle::WindowHandle<'_>,
    ) -> io::Result<bool> {
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = (id, parent);
            Err(io::Error::other(
                "Side panels of extensions are not available on this system yet.",
            ))
        }
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            if self.extension_panel_id().as_deref() == Some(id) {
                self.close_extension_panel();
                return Ok(false);
            }
            self.show_extension_panel(id, None, parent)
        }
    }

    /// Opens the side panel of the extension `id` at `path`, the page the extension set for the
    /// page in front (`chrome.sidePanel.setOptions`), or at its manifest's page when None. A panel
    /// of that extension already open at that page stays as it is; one at another page gives way.
    pub fn show_extension_panel(
        &mut self,
        id: &str,
        path: Option<&str>,
        parent: raw_window_handle::WindowHandle<'_>,
    ) -> io::Result<bool> {
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            let _ = (id, path, parent);
            Err(io::Error::other(
                "Side panels of extensions are not available on this system yet.",
            ))
        }
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            let wanted = path
                .map(|path| path.trim_start_matches('/'))
                .and_then(|path| crate::extensions::popup_address(id, path));
            if path.is_some() && wanted.is_none() {
                return Err(io::Error::other(
                    "That side panel page is not the extension's.",
                ));
            }
            let open_here = |panel: &crate::extensions::ExtensionPanel| {
                panel.extension() == id
                    && wanted
                        .as_deref()
                        .is_none_or(|address| panel.address() == address)
            };
            if self
                .extension_panel
                .borrow()
                .as_ref()
                .is_some_and(open_here)
            {
                return Ok(true);
            }
            // The page of this extension's panel, kept since it was closed: shown again as it was.
            let kept = self
                .parked_panel
                .borrow()
                .as_ref()
                .is_some_and(|(panel, _)| open_here(panel));
            if kept {
                let panel = self
                    .parked_panel
                    .borrow_mut()
                    .take()
                    .map(|(panel, _)| panel);
                self.close_extension_panel();
                *self.extension_panel.borrow_mut() = panel;
                return Ok(true);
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
            let address = wanted
                .or_else(|| {
                    extension
                        .side_panel
                        .as_deref()
                        .and_then(|page| crate::extensions::popup_address(id, page))
                })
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
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            self.extension_panel
                .borrow()
                .as_ref()
                .map(|panel| panel.extension().to_owned())
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            None
        }
    }

    /// Whether the open side panel has come into full view (its page loaded and faded in): the
    /// window shows a spinner in the column until then.
    pub fn extension_panel_revealed(&self) -> bool {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            self.extension_panel
                .borrow()
                .as_ref()
                .is_some_and(|panel| panel.revealed())
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        {
            false
        }
    }

    /// Puts the side panel over the column the window drew for it, or out of sight.
    pub fn place_extension_panel(&self, bounds: Option<Viewport>) {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if let Some(panel) = self.extension_panel.borrow().as_ref() {
            panel.place(bounds);
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let _ = bounds;
    }

    /// Closes the side panel: its page is kept out of sight for a while, in place of one kept
    /// before, so that opening it again is at once.
    pub fn close_extension_panel(&self) {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if let Some(panel) = self.extension_panel.borrow_mut().take() {
            panel.park();
            let older = self
                .parked_panel
                .borrow_mut()
                .replace((panel, std::time::Instant::now()));
            if let Some((older, _)) = older {
                older.close();
            }
        }
    }

    /// Ends the side panel, open or kept: the window closes.
    pub(super) fn end_extension_panels(&self) {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            let open = self.extension_panel.borrow_mut().take();
            let kept = self.parked_panel.borrow_mut().take();
            for panel in open.into_iter().chain(kept.map(|(panel, _)| panel)) {
                panel.close();
            }
        }
    }

    /// Keeps the side panel's "current window" on the page in front, brings it in once its page
    /// has drawn, closes a panel whose page closed it and lets go of a kept one after `KEEP`:
    /// called every turn.
    pub(super) fn watch_extension_panel(&self) {
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            let owner = self.active_browser_id();
            let closing = self.extension_panel.borrow().as_ref().is_some_and(|panel| {
                panel.set_owner(owner);
                !panel.tick()
            });
            if closing && let Some(panel) = self.extension_panel.borrow_mut().take() {
                panel.close();
            }
            let stale = self
                .parked_panel
                .borrow()
                .as_ref()
                .is_some_and(|(panel, since)| since.elapsed() > KEEP || !panel.tick());
            if stale && let Some((panel, _)) = self.parked_panel.borrow_mut().take() {
                panel.close();
            }
        }
    }
}
