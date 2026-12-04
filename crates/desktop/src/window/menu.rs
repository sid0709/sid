use std::io;

use browser_core::site_origin;
use gpui::{Context, PromptLevel, Window};

use crate::app::{self, WindowProfile};

use super::BrowserWindow;

const ZOOM_STEPS: &[u16] = &[
    25, 33, 50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200, 250, 300, 400, 500,
];

#[cfg(target_os = "macos")]
use share_sheet::show as show_share_sheet;

#[cfg(not(target_os = "macos"))]
fn show_share_sheet(_: &Window, _: &str) -> io::Result<()> {
    Err(io::Error::other("Sharing is available on macOS only."))
}

/// The macOS share sheet: NSSharingServicePicker offers the page address to the system's services.
#[cfg(target_os = "macos")]
mod share_sheet {
    use std::io;

    use cocoa::{
        base::{BOOL, YES, id, nil},
        foundation::{NSPoint, NSRect, NSSize, NSString},
    };
    use gpui::Window;
    use objc::{class, msg_send, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// Shows the picker below the top edge of the window's content view, where the toolbar is.
    pub(super) fn show(window: &Window, address: &str) -> io::Result<()> {
        let handle = HasWindowHandle::window_handle(window)
            .map_err(|error| io::Error::other(error.to_string()))?;
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return Err(io::Error::other("The window has no AppKit view."));
        };
        let view = handle.ns_view.as_ptr() as id;
        // SAFETY: The window handler runs on the AppKit main thread, and the content view lives
        // as long as the window. The objects below are autoreleased, so AppKit keeps them.
        unsafe {
            let text: id = msg_send![NSString::alloc(nil).init_str(address), autorelease];
            let url: id = msg_send![class!(NSURL), URLWithString: text];
            if url == nil {
                return Err(io::Error::other("The address is not a valid web address."));
            }
            let items: id = msg_send![class!(NSArray), arrayWithObject: url];
            let picker: id = msg_send![class!(NSSharingServicePicker), alloc];
            let picker: id = msg_send![picker, initWithItems: items];
            let picker: id = msg_send![picker, autorelease];
            let bounds: NSRect = msg_send![view, bounds];
            let flipped: BOOL = msg_send![view, isFlipped];
            // NSMinYEdge (1) and NSMaxYEdge (3) are the edges the picker can open from.
            let (y, edge) = if flipped == YES {
                (0.0, 3_usize)
            } else {
                (bounds.size.height - 1.0, 1_usize)
            };
            let anchor = NSRect::new(
                NSPoint::new((bounds.size.width - 80.0).max(0.0), y),
                NSSize::new(1.0, 1.0),
            );
            let _: () = msg_send![picker, showRelativeToRect: anchor ofView: view preferredEdge: edge];
        }
        Ok(())
    }
}

impl BrowserWindow {
    /// Shares the active web page through the system share sheet.
    pub(crate) fn share_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let address = self
            .tabs
            .active()
            .map(|tab| tab.address.clone())
            .unwrap_or_default();
        let result = if address.starts_with("http://") || address.starts_with("https://") {
            show_share_sheet(window, &address)
        } else {
            Err(io::Error::other("Only web pages can be shared."))
        };
        if let Err(error) = result {
            drop(window.prompt(
                PromptLevel::Warning,
                "Could not share this page",
                Some(&error.to_string()),
                &["OK"],
                cx,
            ));
        }
    }

    pub(crate) fn open_new_window(
        &mut self,
        kind: WindowProfile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_popup(window, cx);
        if let Err(error) = app::new_browser_window(kind, cx) {
            drop(window.prompt(
                PromptLevel::Warning,
                "Could not open a browser window",
                Some(&error.to_string()),
                &["OK"],
                cx,
            ));
        }
    }

    fn zoom_origin(&self) -> Option<String> {
        let address = &self.tabs.active()?.address;
        address
            .contains("://")
            .then(|| site_origin(address))
            .flatten()
    }

    pub(crate) fn page_zoom(&self) -> Option<u16> {
        let zoom = &self.profile.preferences.web;
        Some(
            zoom.site_zoom
                .get(&self.zoom_origin()?)
                .copied()
                .unwrap_or(zoom.zoom),
        )
    }

    pub(crate) fn change_zoom(&mut self, direction: Option<bool>, cx: &mut Context<Self>) {
        let (Some(origin), Some(current)) = (self.zoom_origin(), self.page_zoom()) else {
            return;
        };
        let zoom = &mut self.profile.preferences.web;
        let target = match direction {
            Some(true) => ZOOM_STEPS.iter().copied().find(|step| *step > current),
            Some(false) => ZOOM_STEPS
                .iter()
                .rev()
                .copied()
                .find(|step| *step < current),
            None => Some(zoom.zoom),
        };
        if let Some(target) = target {
            if target == zoom.zoom {
                zoom.site_zoom.remove(&origin);
            } else {
                zoom.site_zoom.insert(origin, target);
            }
            self.engine.set_web_preferences(zoom);
            self.save_profile();
            cx.notify();
        }
    }
}
