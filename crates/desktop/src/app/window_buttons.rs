//! Where a browser window's close, minimize and zoom buttons sit.
#![allow(unexpected_cfgs)]

use gpui::{Pixels, Point};

/// The top and the height of the close button, in points, as low in the title bar as it goes:
/// measured once, since the system gives the same answer every time.
#[cfg(target_os = "macos")]
fn measure() -> Option<(f32, f32)> {
    use std::sync::OnceLock;

    use cocoa::{
        base::id,
        foundation::{NSPoint, NSRect, NSSize},
    };
    use objc::{class, msg_send, sel, sel_impl};

    static MEASURED: OnceLock<Option<(f32, f32)>> = OnceLock::new();
    *MEASURED.get_or_init(|| {
        // NSWindowStyleMaskTitled with NSWindowStyleMaskClosable, and NSWindowCloseButton.
        const STYLE: usize = 1 | 2;
        const CLOSE: usize = 0;
        let content = NSRect::new(NSPoint::new(0., 0.), NSSize::new(100., 100.));
        // SAFETY: Class methods on the main thread: one computes a frame, the other makes a
        // spare button that is only measured.
        let (window, button): (NSRect, NSRect) = unsafe {
            let window =
                msg_send![class!(NSWindow), frameRectForContentRect: content styleMask: STYLE];
            let spare: id =
                msg_send![class!(NSWindow), standardWindowButton: CLOSE forStyleMask: STYLE];
            if spare.is_null() {
                return None;
            }
            (window, msg_send![spare, frame])
        };
        let title_bar = window.size.height - content.size.height;
        let height = button.size.height as f32;
        Some(((title_bar as f32 - height).max(0.), height))
    })
}

/// As low as the title bar goes. A press on any part of a button that hangs below the
/// title bar lands on the view under it and never reaches the button.
#[cfg(target_os = "macos")]
pub(super) fn position() -> Option<Point<Pixels>> {
    let (top, _) = measure()?;
    Some(gpui::point(gpui::px(16.), gpui::px(top)))
}

/// How far below the top of the window the middle of the three buttons is. The rows of the
/// chrome that hold them line their own middles up with it.
#[cfg(target_os = "macos")]
pub(crate) fn center() -> Option<f32> {
    let (top, height) = measure()?;
    Some(top + height / 2.)
}

#[cfg(not(target_os = "macos"))]
pub(super) fn position() -> Option<Point<Pixels>> {
    None
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn center() -> Option<f32> {
    None
}
