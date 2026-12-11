//! The window of a browser Chromium made on its own (`extensions/strays.rs`), as AppKit sees it.
//!
//! Chromium makes such a window and shows it in one go: CEF tells Sid of the browser
//! (`OnAfterCreated`) before the browser is joined to its window, so the window cannot be hidden
//! then and is shown a moment later, in front, with the keyboard. It is hidden as soon as it can
//! be found, with the windows that hang from it (the "added" card Chromium shows after an install
//! comes later, as one of them), and the keyboard goes back to the window that had it.

use cef::{BrowserHost, ImplBrowserHost};
use cocoa::base::{NO, YES, id, nil};
use objc::{class, msg_send, sel, sel_impl};

/// The window a browser's host draws in: its window, or the window of its view. None while the
/// browser has no window yet.
fn window_of(host: &BrowserHost) -> Option<id> {
    let handle: id = host.window_handle().cast();
    if handle.is_null() {
        return None;
    }
    // SAFETY: CEF's live window or view, used on the AppKit thread; checked for null first.
    unsafe {
        let is_window: cocoa::base::BOOL = msg_send![handle, isKindOfClass: class!(NSWindow)];
        let window: id = if is_window == YES {
            handle
        } else {
            msg_send![handle, window]
        };
        (!window.is_null()).then_some(window)
    }
}

/// Hides the stray's window and every window that hangs from it, and makes them deaf to the
/// mouse, or shows them again. False when the browser has no window yet.
pub(crate) fn set_visible(host: &BrowserHost, visible: bool) -> bool {
    let Some(window) = window_of(host) else {
        return false;
    };
    // SAFETY: a live window and its live child windows, on the AppKit thread.
    unsafe {
        set_window_visible(window, visible);
        let children: id = msg_send![window, childWindows];
        if !children.is_null() {
            let count: usize = msg_send![children, count];
            for index in 0..count {
                let child: id = msg_send![children, objectAtIndex: index];
                if !child.is_null() {
                    set_window_visible(child, visible);
                }
            }
        }
    }
    true
}

/// # Safety
/// `window` is a live NSWindow, used on the AppKit thread.
unsafe fn set_window_visible(window: id, visible: bool) {
    // SAFETY: as the caller says.
    unsafe {
        let alpha: f64 = if visible { 1.0 } else { 0.0 };
        let now: f64 = msg_send![window, alphaValue];
        if now != alpha {
            let _: () = msg_send![window, setAlphaValue: alpha];
        }
        let _: () = msg_send![window, setIgnoresMouseEvents: if visible { NO } else { YES }];
    }
}

/// The window that had the keyboard before a stray was shown, held until the stray is decided.
pub(crate) struct KeyWindow(id);

impl KeyWindow {
    /// The application's key window now, if it has one.
    pub(crate) fn current() -> Option<Self> {
        // SAFETY: NSApp and its key window are used on the AppKit thread; the window is retained
        // for as long as this value lives.
        unsafe {
            let app: id = msg_send![class!(NSApplication), sharedApplication];
            let window: id = msg_send![app, keyWindow];
            if window == nil {
                return None;
            }
            let _: id = msg_send![window, retain];
            Some(Self(window))
        }
    }

    /// Gives the keyboard back to this window when the stray of `host`, or a window that hangs
    /// from it, has taken it.
    pub(crate) fn give_back_from(&self, host: &BrowserHost) {
        let Some(stray) = window_of(host) else {
            return;
        };
        // SAFETY: live windows (this one is retained), on the AppKit thread.
        unsafe {
            let app: id = msg_send![class!(NSApplication), sharedApplication];
            let key: id = msg_send![app, keyWindow];
            if key == nil || key == self.0 {
                return;
            }
            let parent: id = msg_send![key, parentWindow];
            if key != stray && parent != stray {
                return;
            }
            let visible: cocoa::base::BOOL = msg_send![self.0, isVisible];
            if visible == YES {
                let _: () = msg_send![self.0, makeKeyWindow];
            }
        }
    }
}

impl Drop for KeyWindow {
    fn drop(&mut self) {
        // SAFETY: the window was retained in `current`, on the AppKit thread.
        unsafe {
            let _: () = msg_send![self.0, release];
        }
    }
}
