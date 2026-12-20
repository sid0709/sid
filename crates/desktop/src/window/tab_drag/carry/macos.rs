#![allow(unexpected_cfgs)]

use cocoa::{
    base::{id, nil},
    foundation::NSRect,
};
use gpui::{AnyWindowHandle, AsyncApp, Bounds, Pixels, Point, Window, px, size};
use objc::{msg_send, sel, sel_impl};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

fn ns_window(window: &Window) -> Option<id> {
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    let view: id = handle.ns_view.as_ptr().cast();
    // SAFETY: GPUI's view, live on the main thread.
    let ns_window: id = unsafe { msg_send![view, window] };
    (!ns_window.is_null()).then_some(ns_window)
}

/// Puts the window `top` in front of the window `under` when it is behind it.
pub(super) fn bring_over(top: AnyWindowHandle, under: AnyWindowHandle, cx: &mut AsyncApp) {
    let find = |handle: AnyWindowHandle, cx: &mut AsyncApp| {
        handle
            .update(cx, |_, window, _| ns_window(window))
            .ok()
            .flatten()
    };
    let (Some(top), Some(under)) = (find(top, cx), find(under, cx)) else {
        return;
    };
    // SAFETY: Both windows, just seen alive, on the main thread, outside GPUI's updates.
    unsafe {
        let above: isize = msg_send![top, orderedIndex];
        let below: isize = msg_send![under, orderedIndex];
        if above > below {
            let _: () = msg_send![top, orderFront: nil];
        }
    }
}

/// How see-through the window is: 0 out of sight, 1 in it.
pub(super) fn set_alpha(window: &Window, alpha: f64) {
    let Some(ns_window) = ns_window(window) else {
        return;
    };
    // SAFETY: The window, alive, on the main thread. Its alpha calls nothing back.
    unsafe {
        let _: () = msg_send![ns_window, setAlphaValue: alpha];
    }
}

/// Puts the window's top left corner at `origin` (from the top left corner of the primary
/// display), keeping its size. Called outside any GPUI update: moving a window tells GPUI.
pub(super) fn place(handle: AnyWindowHandle, origin: Point<Pixels>, cx: &mut AsyncApp) {
    let Ok(Some(ns_window)) = handle.update(cx, |_, window, _| ns_window(window)) else {
        return;
    };
    // SAFETY: The window, just seen alive, on the main thread, outside GPUI's updates.
    unsafe {
        let frame: NSRect = msg_send![ns_window, frame];
        let bounds: Bounds<Pixels> = Bounds::new(
            origin,
            size(px(frame.size.width as f32), px(frame.size.height as f32)),
        );
        let rect = crate::window::screen::appkit_frame(bounds);
        let moved = (rect.origin.x - frame.origin.x).abs() >= 0.5
            || (rect.origin.y - frame.origin.y).abs() >= 0.5;
        if moved {
            let _: () = msg_send![ns_window, setFrameOrigin: rect.origin];
        }
    }
}
