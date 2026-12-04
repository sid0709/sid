//! Where a browser window's close, minimize and zoom buttons sit.
#![allow(unexpected_cfgs)]

use gpui::{Pixels, Point};

/// As low as the title bar goes. A press on any part of a button that hangs below the
/// title bar lands on the view under it and never reaches the button.
#[cfg(target_os = "macos")]
pub(super) fn position() -> Option<Point<Pixels>> {
    use cocoa::{
        base::id,
        foundation::{NSPoint, NSRect, NSSize},
    };
    use objc::{class, msg_send, sel, sel_impl};

    // NSWindowStyleMaskTitled with NSWindowStyleMaskClosable, and NSWindowCloseButton.
    const STYLE: usize = 1 | 2;
    const CLOSE: usize = 0;
    let content = NSRect::new(NSPoint::new(0., 0.), NSSize::new(100., 100.));
    // SAFETY: Class methods on the main thread: one computes a frame, the other makes a
    // spare button that is only measured.
    let (window, button): (NSRect, NSRect) = unsafe {
        let window = msg_send![class!(NSWindow), frameRectForContentRect: content styleMask: STYLE];
        let spare: id =
            msg_send![class!(NSWindow), standardWindowButton: CLOSE forStyleMask: STYLE];
        if spare.is_null() {
            return None;
        }
        (window, msg_send![spare, frame])
    };
    let title_bar = window.size.height - content.size.height;
    Some(gpui::point(
        gpui::px(16.),
        gpui::px((title_bar - button.size.height).max(0.) as f32),
    ))
}

#[cfg(not(target_os = "macos"))]
pub(super) fn position() -> Option<Point<Pixels>> {
    None
}
