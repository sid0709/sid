//! Brings a window of Sid's to the front, for the windows that open when the person chooses
//! something in a menu: the profile picker.

use gpui::Window;

/// Shows the window to the person: out of the Dock if it was minimized, with Sid unhidden, over
/// the other windows and with the keyboard. `Window::activate_window` only orders a window to the
/// front, and a window that is minimized stays in the Dock then, so the person who chooses
/// "Manage Profiles" again, after putting the picker away, sees nothing happen.
pub(crate) fn bring_to_front(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::restore(window);
    window.activate_window();
}

#[cfg(target_os = "macos")]
mod macos {
    #![allow(unexpected_cfgs)]

    use cocoa::base::{BOOL, YES, id, nil};
    use gpui::Window;
    use objc::{class, msg_send, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    pub(super) fn restore(window: &Window) {
        let Ok(handle) = HasWindowHandle::window_handle(window) else {
            return;
        };
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return;
        };
        // SAFETY: This runs on the main thread, where GPUI runs the window's code, with the
        // window's own view; the window is checked for null before use.
        unsafe {
            let view: id = handle.ns_view.as_ptr().cast();
            let ns_window: id = msg_send![view, window];
            if ns_window.is_null() {
                return;
            }
            let app: id = msg_send![class!(NSApplication), sharedApplication];
            let hidden: BOOL = msg_send![app, isHidden];
            if hidden == YES {
                let _: () = msg_send![app, unhide: nil];
            }
            let minimized: BOOL = msg_send![ns_window, isMiniaturized];
            if minimized == YES {
                let _: () = msg_send![ns_window, deminiaturize: nil];
            }
        }
    }
}
