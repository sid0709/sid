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

/// Where the close button goes in a window whose top row is `row` px tall: the three buttons
/// share the row's middle, as the canvas draws them, so that they, the spaces and the tabs stand
/// on one line. A button cannot go lower than the title bar lets it, so on a system whose title
/// bar is short they are a little above the middle.
#[cfg(target_os = "macos")]
pub(super) fn position_in(row: f32) -> Option<Point<Pixels>> {
    let (lowest, height) = measure()?;
    Some(gpui::point(
        gpui::px(16.),
        gpui::px(top_in(row, lowest, height)),
    ))
}

/// How far below the top of the window the buttons start, for a row `row` tall: centered in it,
/// but never lower than `lowest`, where the title bar ends, and never above the window.
#[cfg(any(target_os = "macos", test))]
fn top_in(row: f32, lowest: f32, height: f32) -> f32 {
    (row / 2. - height / 2.).clamp(0., lowest.max(0.))
}

#[cfg(not(target_os = "macos"))]
pub(super) fn position() -> Option<Point<Pixels>> {
    None
}

#[cfg(not(target_os = "macos"))]
pub(super) fn position_in(_row: f32) -> Option<Point<Pixels>> {
    None
}

#[cfg(test)]
mod tests {
    use super::top_in;

    /// The buttons' middle is the row's middle, as far as the title bar lets them go down.
    #[test]
    fn the_buttons_are_centered_in_the_row_as_far_as_the_title_bar_lets_them() {
        // A 14 px button in the canvas's 46 px row: 16 px from the top, its middle at 23.
        assert_eq!(top_in(46., 18., 14.), 16.);
        assert_eq!(top_in(46., 18., 16.), 15.);
        // A title bar that ends higher keeps them from going down to the middle.
        assert_eq!(top_in(46., 14., 14.), 14.);
        // Never above the window, whatever the row.
        assert_eq!(top_in(10., 18., 14.), 0.);
        assert_eq!(top_in(46., 0., 14.), 0.);
    }
}
