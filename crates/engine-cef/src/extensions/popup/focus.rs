//! What has the keyboard when an extension's popup loses it, and whether the popup closes for it
//! (`popup.rs`): as Chrome's popup, it closes when the person goes back to Sid's window or to
//! another application, and stays when a window of Chromium's own takes the keyboard for a moment.

use cocoa::base::{id, nil};
use objc::{class, msg_send, sel, sel_impl};

/// What has the keyboard now, for the diagnostics log (names of classes only, never a
/// title), and whether the popup closes for it: Sid's window, or another application.
pub(super) fn key_window_kind(sid_window: id) -> (String, bool) {
    // SAFETY: AppKit's own objects, read on the main thread.
    unsafe {
        let application: id = msg_send![class!(NSApplication), sharedApplication];
        let active: bool = msg_send![application, isActive];
        if !active {
            return ("another application".to_owned(), true);
        }
        let key: id = msg_send![application, keyWindow];
        if key == nil {
            return ("no window".to_owned(), false);
        }
        if key == sid_window {
            return ("Sid's own window".to_owned(), true);
        }
        let class: id = msg_send![key, className];
        let name: *const std::os::raw::c_char = msg_send![class, UTF8String];
        let name = if name.is_null() {
            String::from("?")
        } else {
            std::ffi::CStr::from_ptr(name)
                .to_string_lossy()
                .into_owned()
        };
        let level: i64 = msg_send![key, level];
        let visible: bool = msg_send![key, isVisible];
        (
            format!("a window of class {name} (level {level}, visible {visible})"),
            false,
        )
    }
}
