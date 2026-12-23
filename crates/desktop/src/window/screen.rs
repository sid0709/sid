//! Where the pointer and the windows are on the screen. A tab released outside its window is
//! dropped on the window under the pointer, and that needs these positions. Each platform gives
//! them differently, so the reading is kept here:
//!
//! - Windows: window bounds are screen coordinates, so the release point is the window's origin
//!   plus the event position.
//! - macOS: GPUI's bounds are relative to each window's own screen, so the positions come from
//!   AppKit, which measures y from the bottom edge of the primary screen.
//! - Wayland: a client is not told where its windows or the pointer are. There a tab released
//!   outside its window opens a window of its own.

use gpui::{Bounds, MouseUpEvent, Pixels, Point, Window};

/// Where the pointer was on the screen when the tab was released, or None when the platform
/// does not tell.
#[cfg(target_os = "macos")]
pub(crate) fn release_point(_event: &MouseUpEvent, _window: &Window) -> Option<Point<Pixels>> {
    macos::pointer()
}

/// Where the pointer was on the screen when the tab was released, or None when the platform
/// does not tell.
#[cfg(not(target_os = "macos"))]
pub(crate) fn release_point(event: &MouseUpEvent, window: &Window) -> Option<Point<Pixels>> {
    if on_wayland() {
        return None;
    }
    Some(window.bounds().origin + event.position)
}

/// Where the pointer is on the screen now, or None when the platform does not tell.
#[cfg(target_os = "macos")]
pub(crate) fn pointer_now(_window: &Window) -> Option<Point<Pixels>> {
    macos::pointer()
}

/// Where the pointer is on the screen now, or None when the platform does not tell.
#[cfg(not(target_os = "macos"))]
pub(crate) fn pointer_now(window: &Window) -> Option<Point<Pixels>> {
    if on_wayland() {
        return None;
    }
    Some(window.bounds().origin + window.mouse_position())
}

/// Where a window is on the screen, or None when the platform does not tell.
#[cfg(target_os = "macos")]
pub(crate) fn window_frame(window: &Window) -> Option<Bounds<Pixels>> {
    macos::frame(window)
}

/// Where a window is on the screen, or None when the platform does not tell.
#[cfg(not(target_os = "macos"))]
pub(crate) fn window_frame(window: &Window) -> Option<Bounds<Pixels>> {
    (!on_wayland()).then(|| window.bounds())
}

/// Where the pointer is now, measured from the window's top left corner, or None when the platform
/// does not tell. It is asked of the system and not worked out from the window's mouse events: a
/// page has a view of its own, and while the page has the keyboard that view is sent the mouse's
/// moves, so the window hears of none of them.
#[cfg(target_os = "macos")]
pub(crate) fn pointer_in_window(window: &Window) -> Option<Point<Pixels>> {
    macos::pointer_in_window(window)
}

/// Where the pointer is now, measured from the window's top left corner, or None when the platform
/// does not tell. It is asked of the system: the pointer may be over a menu's panel.
#[cfg(target_os = "windows")]
pub(crate) fn pointer_in_window(window: &Window) -> Option<Point<Pixels>> {
    let handle = crate::app::hwnd::of(window).ok()?;
    let (x, y) = platform_windows::panel::pointer_in(handle).ok()?;
    let scale = window.scale_factor();
    Some(gpui::point(
        gpui::px(x as f32 / scale),
        gpui::px(y as f32 / scale),
    ))
}

/// Where the pointer is now, measured from the window's top left corner, or None when the platform
/// does not tell.
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(crate) fn pointer_in_window(_window: &Window) -> Option<Point<Pixels>> {
    None
}

/// `bounds`, measured from the top left corner of the primary display, as AppKit measures a
/// window's frame: from the bottom left corner of the primary display.
#[cfg(target_os = "macos")]
pub(crate) fn appkit_frame(bounds: Bounds<Pixels>) -> cocoa::foundation::NSRect {
    macos::appkit_frame(bounds)
}

#[cfg(target_os = "linux")]
fn on_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
}

#[cfg(all(not(target_os = "linux"), not(target_os = "macos")))]
fn on_wayland() -> bool {
    false
}

#[cfg(target_os = "macos")]
mod macos {
    use cocoa::foundation::{NSPoint, NSRect};
    use gpui::{Bounds, Pixels, Point, Window, point, px, size};
    use objc::{class, msg_send, runtime::Object, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// The height of the primary screen, which AppKit measures from the bottom of.
    fn primary_height() -> f64 {
        unsafe {
            let screens: *mut Object = msg_send![class!(NSScreen), screens];
            let primary: *mut Object = msg_send![screens, objectAtIndex: 0usize];
            let frame: NSRect = msg_send![primary, frame];
            frame.size.height
        }
    }

    pub(super) fn appkit_frame(bounds: Bounds<Pixels>) -> NSRect {
        let width = f64::from(bounds.size.width);
        let height = f64::from(bounds.size.height);
        let top = f64::from(bounds.origin.y);
        NSRect::new(
            cocoa::foundation::NSPoint::new(
                f64::from(bounds.origin.x),
                primary_height() - top - height,
            ),
            cocoa::foundation::NSSize::new(width, height),
        )
    }

    pub(super) fn pointer() -> Option<Point<Pixels>> {
        let location: NSPoint = unsafe { msg_send![class!(NSEvent), mouseLocation] };
        let y = primary_height() - location.y;
        Some(point(px(location.x as f32), px(y as f32)))
    }

    pub(super) fn pointer_in_window(window: &Window) -> Option<Point<Pixels>> {
        let pointer = pointer()?;
        let frame = frame(window)?;
        Some(point(
            pointer.x - frame.origin.x,
            pointer.y - frame.origin.y,
        ))
    }

    pub(super) fn frame(window: &Window) -> Option<Bounds<Pixels>> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
            return None;
        };
        let frame: NSRect = unsafe {
            let view = appkit.ns_view.as_ptr() as *mut Object;
            let ns_window: *mut Object = msg_send![view, window];
            if ns_window.is_null() {
                return None;
            }
            msg_send![ns_window, frame]
        };
        let top = primary_height() - frame.origin.y - frame.size.height;
        Some(Bounds::new(
            point(px(frame.origin.x as f32), px(top as f32)),
            size(px(frame.size.width as f32), px(frame.size.height as f32)),
        ))
    }
}
