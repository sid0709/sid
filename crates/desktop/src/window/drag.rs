//! Moving the window by the parts of its chrome that are made for it.
//!
//! On macOS a window with a transparent title bar moves when a press in the strip where the title
//! bar would be is dragged, whatever is drawn there. A press on the address bar's text never
//! reached it: the window followed the pointer, and the text could not be selected by dragging.
//! So the window's view is told that a press on it does not move the window, and the places that
//! should move it, the empty parts of the toolbar and of the sidebars, say so themselves: a
//! [`handle`] starts the drag when it is pressed, and zooms the window when it is pressed twice,
//! as a title bar does. What is not a handle is the app's own, in whatever strip it lies.
//!
//! Where the platform moves windows by itself (Windows reads a handle as the title bar) the press
//! is left to it.

use gpui::{App, Div, MouseButton, MouseDownEvent, Window, div, prelude::*};

/// An empty part of the window's chrome that moves the window when it is dragged, and zooms it
/// when it is pressed twice, as a title bar does. What lies in it must not take a press itself,
/// or the window would move as well: a handle holds words and pictures, and no buttons.
pub(crate) fn handle() -> Div {
    div()
        .window_control_area(gpui::WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, press)
}

fn press(event: &MouseDownEvent, window: &mut Window, _: &mut App) {
    if event.click_count >= 2 {
        window.titlebar_double_click();
    } else {
        begin(window);
    }
}

/// Starts moving the window with the pointer, for the press being handled.
#[cfg(target_os = "macos")]
fn begin(window: &Window) {
    macos::begin(window);
}

/// Starts moving the window with the pointer, for the press being handled.
#[cfg(not(target_os = "macos"))]
fn begin(window: &Window) {
    window.start_window_move();
}

/// What a window keeps for as long as it takes part. On macOS it is its view's word that a press
/// on it does not move the window; elsewhere it holds nothing.
pub(crate) struct Adopted {
    #[cfg(target_os = "macos")]
    view: Option<usize>,
}

/// Has the window move by its handles only.
pub(crate) fn adopt(window: &Window) -> Adopted {
    Adopted {
        #[cfg(target_os = "macos")]
        view: macos::adopt(window),
    }
}

#[cfg(target_os = "macos")]
impl Drop for Adopted {
    fn drop(&mut self) {
        if let Some(view) = self.view {
            macos::release(view);
        }
    }
}

#[cfg(target_os = "macos")]
mod macos {
    #![allow(unexpected_cfgs)]

    use std::sync::{Mutex, Once};

    use cocoa::base::id;
    use gpui::Window;
    use objc::{
        class, msg_send,
        runtime::{BOOL, Class, Imp, NO, Object, Sel, class_addMethod, object_getClass},
        sel, sel_impl,
    };
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// NSEventTypeLeftMouseDown.
    const LEFT_MOUSE_DOWN: usize = 1;

    /// The addresses of the views of the windows that move by their handles only.
    static ADOPTED: Mutex<Vec<usize>> = Mutex::new(Vec::new());
    static PATCHED: Once = Once::new();

    fn view(window: &Window) -> Option<id> {
        let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
        else {
            return None;
        };
        Some(handle.ns_view.as_ptr().cast())
    }

    /// Tells the window's view that a press on it does not move the window, and gives back the
    /// view's address, to forget it by when the window is done.
    pub(super) fn adopt(window: &Window) -> Option<usize> {
        let view = view(window)?;
        PATCHED.call_once(|| {
            // The method answers with a BOOL, and takes the receiver and the selector.
            #[cfg(target_arch = "aarch64")]
            let types = c"B@:";
            #[cfg(not(target_arch = "aarch64"))]
            let types = c"c@:";
            let answer: extern "C" fn(&Object, Sel) -> BOOL = mouse_down_can_move_window;
            // SAFETY: GPUI's view is live on the main thread. The class is the view's own, which
            // has no such method of its own, so this adds one and leaves NSView's alone.
            unsafe {
                let class = object_getClass(view as *const Object) as *mut Class;
                let answer =
                    std::mem::transmute::<extern "C" fn(&Object, Sel) -> BOOL, Imp>(answer);
                class_addMethod(class, sel!(mouseDownCanMoveWindow), answer, types.as_ptr());
            }
        });
        let address = view as usize;
        ADOPTED.lock().ok()?.push(address);
        Some(address)
    }

    /// The view's window is done: its address may be another view's.
    pub(super) fn release(address: usize) {
        if let Ok(mut views) = ADOPTED.lock() {
            views.retain(|view| *view != address);
        }
    }

    /// What AppKit asks of the view on a press, to know whether the press may move the window.
    extern "C" fn mouse_down_can_move_window(this: &Object, _: Sel) -> BOOL {
        let address = this as *const Object as usize;
        if ADOPTED.lock().is_ok_and(|views| views.contains(&address)) {
            return NO;
        }
        // SAFETY: A view of the class that is not one of ours: it is as NSView would answer.
        unsafe { msg_send![super(this, class!(NSView)), mouseDownCanMoveWindow] }
    }

    /// Starts moving the window with the pointer, for the press that is being handled.
    pub(super) fn begin(window: &Window) {
        let Some(view) = view(window) else {
            return;
        };
        // SAFETY: This runs in the handling of a press, on the main thread, with the window's own
        // view. The event is the one AppKit is delivering, and only a left press may start a drag.
        unsafe {
            let ns_window: id = msg_send![view, window];
            let app: id = msg_send![class!(NSApplication), sharedApplication];
            let event: id = msg_send![app, currentEvent];
            if ns_window.is_null() || event.is_null() {
                return;
            }
            let kind: usize = msg_send![event, type];
            if kind == LEFT_MOUSE_DOWN {
                let _: () = msg_send![ns_window, performWindowDragWithEvent: event];
            }
        }
    }
}
