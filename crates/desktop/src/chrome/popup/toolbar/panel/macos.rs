//! The panel's windows, as AppKit has them: where a point of the window is on the screen, how a
//! panel is made a menu's, and where it is put.

#![allow(unexpected_cfgs)]

use cocoa::{
    base::{id, nil},
    foundation::{NSPoint, NSRect, NSSize},
};
use gpui::{AnyWindowHandle, App, Window};
use objc::{
    class, msg_send,
    runtime::{BOOL, NO, YES},
    sel, sel_impl,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::place::{Screen, Spot};

/// `NSWindowCollectionBehaviorTransient`, `IgnoresCycle` and `FullScreenAuxiliary`: the panel
/// stays out of Mission Control and of ⌘` and may show over a window in full screen.
const COLLECTION: usize = (1 << 3) | (1 << 6) | (1 << 8);

fn view(window: &Window) -> Option<id> {
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    Some(handle.ns_view.as_ptr().cast())
}

fn ns_window(window: &Window) -> Option<id> {
    let view = view(window)?;
    // SAFETY: GPUI's view, live on the main thread.
    let ns_window: id = unsafe { msg_send![view, window] };
    (!ns_window.is_null()).then_some(ns_window)
}

/// Where the point `x`, `y` of the window (from its top left, in points) is on the screen, in
/// AppKit's points, and the room windows may use on the screen it is on.
pub(super) fn to_screen(window: &Window, x: f32, y: f32) -> Option<(f64, f64, Screen)> {
    let view = view(window)?;
    // SAFETY: GPUI's view and its window, live on the main thread; the rectangles are values.
    unsafe {
        let ns_window: id = msg_send![view, window];
        if ns_window.is_null() {
            return None;
        }
        let bounds: NSRect = msg_send![view, bounds];
        let flipped: BOOL = msg_send![view, isFlipped];
        let y = if flipped == YES {
            f64::from(y)
        } else {
            bounds.size.height - f64::from(y)
        };
        let in_view = NSRect::new(
            NSPoint::new(bounds.origin.x + f64::from(x), bounds.origin.y + y),
            NSSize::new(0., 0.),
        );
        let in_window: NSRect = msg_send![view, convertRect: in_view toView: nil];
        let on_screen: NSRect = msg_send![ns_window, convertRectToScreen: in_window];
        let point = on_screen.origin;
        Some((point.x, point.y, free_part(point, ns_window)))
    }
}

/// The visible part of the screen `point` is on, without the menu bar and the Dock; of the
/// window's screen if the point is on none.
unsafe fn free_part(point: NSPoint, ns_window: id) -> Screen {
    unsafe {
        let screens: id = msg_send![class!(NSScreen), screens];
        let count: usize = msg_send![screens, count];
        let mut chosen: id = msg_send![ns_window, screen];
        for index in 0..count {
            let screen: id = msg_send![screens, objectAtIndex: index];
            let frame: NSRect = msg_send![screen, frame];
            if point.x >= frame.origin.x
                && point.x < frame.origin.x + frame.size.width
                && point.y > frame.origin.y
                && point.y <= frame.origin.y + frame.size.height
            {
                chosen = screen;
                break;
            }
        }
        if chosen.is_null() {
            // No screen is known: room enough for a menu under the point, and none to the sides.
            return Screen {
                left: point.x - 4000.,
                right: point.x + 4000.,
                bottom: point.y - 1000.,
                top: point.y + 1000.,
            };
        }
        let visible: NSRect = msg_send![chosen, visibleFrame];
        Screen {
            left: visible.origin.x,
            right: visible.origin.x + visible.size.width,
            bottom: visible.origin.y,
            top: visible.origin.y + visible.size.height,
        }
    }
}

/// Makes the panel a menu's: it draws its own shadow, never becomes the key window (GPUI's view
/// never asks to), goes when Sid is not the active app, and shows no window buttons.
pub(super) fn configure(window: &Window) {
    let Some(ns_window) = ns_window(window) else {
        return;
    };
    // SAFETY: The new panel, on the main thread. None of these calls back into GPUI.
    unsafe {
        let _: () = msg_send![ns_window, setHasShadow: NO];
        let _: () = msg_send![ns_window, setBecomesKeyOnlyIfNeeded: YES];
        let _: () = msg_send![ns_window, setHidesOnDeactivate: YES];
        let _: () = msg_send![ns_window, setCollectionBehavior: COLLECTION];
        // NSWindowCloseButton, NSWindowMiniaturizeButton and NSWindowZoomButton.
        for kind in 0..3_usize {
            let button: id = msg_send![ns_window, standardWindowButton: kind];
            if !button.is_null() {
                let _: () = msg_send![button, setHidden: YES];
            }
        }
    }
}

/// Puts the panel at `spot`, and shows it if `show`. It is done after the frame: moving a
/// window tells GPUI, which is busy while it draws and would miss the news.
pub(super) fn place(panel: AnyWindowHandle, spot: Spot, show: bool, cx: &mut App) {
    cx.spawn(async move |cx| {
        let Ok(Some(ns_window)) = panel.update(cx, |_, window, _| ns_window(window)) else {
            return;
        };
        let frame = NSRect::new(
            NSPoint::new(spot.left, spot.top - spot.height),
            NSSize::new(spot.width, spot.height),
        );
        // SAFETY: The panel's window, just seen alive, on the main thread, and outside the
        // drawing of any window.
        unsafe {
            let _: () = msg_send![ns_window, setFrame: frame display: YES];
            if show {
                let _: () = msg_send![ns_window, orderFront: nil];
            }
        }
    })
    .detach();
}
