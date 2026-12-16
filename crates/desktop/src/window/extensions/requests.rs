//! What extensions ask of this window beyond a click on their button
//! (`engine_cef::ExtensionRequest`): their side panel opened at the page they set for the tab
//! (`chrome.sidePanel.open()`, which Claude and other side panel extensions call when their
//! button is pressed) or closed, and their button pressed from their keyboard shortcut.

use engine_cef::ExtensionRequest;
use gpui::{Context, Window};
use raw_window_handle::HasWindowHandle;

use crate::window::BrowserWindow;

impl BrowserWindow {
    /// On the window's tick: answers what extensions asked of this window's pages.
    pub(crate) fn answer_extension_requests(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.kind.is_private() {
            return;
        }
        self.run_waiting_press(window, cx);
        for request in self.engine.take_extension_requests() {
            match request {
                ExtensionRequest::OpenPanel { extension, path } => {
                    let Ok(parent) = HasWindowHandle::window_handle(window) else {
                        continue;
                    };
                    if let Err(error) =
                        self.engine
                            .show_extension_panel(&extension, Some(&path), parent)
                    {
                        engine_cef::diagnostic(
                            "extensions",
                            &format!("side panel of {extension} at {path}: {error}"),
                        );
                    }
                    cx.notify();
                }
                ExtensionRequest::ClosePanel { extension } => {
                    if self.engine.extension_panel_id().as_deref() == Some(extension.as_str()) {
                        self.engine.close_extension_panel();
                        cx.notify();
                    }
                }
                ExtensionRequest::PressButton { extension } => {
                    self.press_extension(extension, window, cx);
                }
                ExtensionRequest::ActivateTab { tab } => {
                    // As a click on the tab: the extension asked for it to be in front.
                    if self.tabs.active().map(|active| active.id) != Some(tab) {
                        self.show_only(tab, window, cx);
                    }
                }
            }
        }
    }
}
