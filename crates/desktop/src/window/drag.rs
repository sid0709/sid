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
//! On macOS the move is Sid's own: the system's drag (`performWindowDragWithEvent:`) lost the spot
//! the window was held by when the pointer crossed to a display of another scale, and the window
//! ended up under a different part of the pointer. Sid keeps how far the pointer was from the
//! window's corner when it was pressed, in the screen's own points, and puts the window that far
//! from the pointer for as long as the button is down.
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

fn press(event: &MouseDownEvent, window: &mut Window, cx: &mut App) {
    if event.click_count >= 2 {
        window.titlebar_double_click();
    } else {
        begin(window, cx);
    }
}

/// Starts moving the window with the pointer, for the press being handled.
#[cfg(target_os = "macos")]
fn begin(window: &Window, cx: &mut App) {
    macos::begin(window, cx);
}

/// Starts moving the window with the pointer, for the press being handled.
#[cfg(not(target_os = "macos"))]
fn begin(window: &Window, _: &mut App) {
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

    use std::{
        sync::{
            Mutex, Once,
            atomic::{AtomicU64, Ordering},
        },
        time::Duration,
    };

    use cocoa::{
        base::id,
        foundation::{NSPoint, NSRect},
    };
    use gpui::{App, Window};
    use objc::{
        class, msg_send,
        runtime::{BOOL, Class, Imp, NO, Object, Sel, class_addMethod, object_getClass},
        sel, sel_impl,
    };
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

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

    /// How often the window is put where the pointer wants it, a little under a display frame.
    const TICK: Duration = Duration::from_millis(6);

    /// Counts the drags, so that a new press ends the one before it.
    static DRAGS: AtomicU64 = AtomicU64::new(0);

    /// Starts moving the window with the pointer, for the press that is being handled.
    ///
    /// The window is not moved here: moving it tells gpui, which is busy with this press. A task
    /// does it between presses, until the button is let go.
    pub(super) fn begin(window: &Window, cx: &mut App) {
        let Some(ns_view) = view(window) else {
            return;
        };
        // SAFETY: This runs in the handling of a press, on the main thread, with the window's own
        // view.
        let Some(grab) = (unsafe { grab(ns_view) }) else {
            return;
        };
        let drag = DRAGS.fetch_add(1, Ordering::SeqCst) + 1;
        window
            .spawn(cx, async move |cx| {
                loop {
                    cx.background_executor().timer(TICK).await;
                    if DRAGS.load(Ordering::SeqCst) != drag || !left_button_down() {
                        break;
                    }
                    // The window may be gone by now; its view is asked for again every time.
                    let Ok(Some(ns_view)) = cx.update(|window, _| view(window)) else {
                        break;
                    };
                    // SAFETY: A task of the foreground runs on the main thread, outside the
                    // handling of any event, with the view of a window that was just seen alive.
                    unsafe { follow(ns_view, grab) };
                }
            })
            .detach();
    }

    fn left_button_down() -> bool {
        // SAFETY: A class method that reads the state of the buttons.
        let buttons: usize = unsafe { msg_send![class!(NSEvent), pressedMouseButtons] };
        buttons & 1 != 0
    }

    /// Where the pointer is on the screens, in the points they all share, from the bottom left.
    unsafe fn pointer() -> NSPoint {
        unsafe { msg_send![class!(NSEvent), mouseLocation] }
    }

    /// How far the pointer is from the window's corner now.
    unsafe fn grab(ns_view: id) -> Option<(f64, f64)> {
        unsafe {
            let ns_window: id = msg_send![ns_view, window];
            if ns_window.is_null() {
                return None;
            }
            let frame: NSRect = msg_send![ns_window, frame];
            let pointer = pointer();
            Some((pointer.x - frame.origin.x, pointer.y - frame.origin.y))
        }
    }

    /// Puts the window where the pointer is, the same distance from it as when it was pressed.
    unsafe fn follow(ns_view: id, grab: (f64, f64)) {
        unsafe {
            let ns_window: id = msg_send![ns_view, window];
            if ns_window.is_null() {
                return;
            }
            let frame: NSRect = msg_send![ns_window, frame];
            let pointer = pointer();
            let top = top_of_screen(pointer);
            let wanted = origin(pointer.x, pointer.y, grab, frame.size.height, top);
            if wanted != (frame.origin.x, frame.origin.y) {
                let _: () = msg_send![ns_window, setFrameOrigin: NSPoint::new(wanted.0, wanted.1)];
            }
        }
    }

    /// The top of the room a window may use on the screen the pointer is on, under the menu bar.
    unsafe fn top_of_screen(pointer: NSPoint) -> Option<f64> {
        unsafe {
            let screens: id = msg_send![class!(NSScreen), screens];
            let count: usize = msg_send![screens, count];
            for index in 0..count {
                let screen: id = msg_send![screens, objectAtIndex: index];
                let full: NSRect = msg_send![screen, frame];
                let inside = pointer.x >= full.origin.x
                    && pointer.x < full.origin.x + full.size.width
                    && pointer.y >= full.origin.y
                    && pointer.y < full.origin.y + full.size.height;
                if inside {
                    let usable: NSRect = msg_send![screen, visibleFrame];
                    return Some(usable.origin.y + usable.size.height);
                }
            }
            None
        }
    }

    /// The corner a window goes to: as far from the pointer as it was when pressed, and not so
    /// high that its top is under the menu bar, where it could not be reached.
    ///
    /// It lies on whole points. The pointer is at half points on a Retina screen, and the page's
    /// own window, which follows this one and is put on whole points by the engine, would be
    /// pulled back by half a point at every step: the page would tremble.
    fn origin(x: f64, y: f64, grab: (f64, f64), height: f64, top: Option<f64>) -> (f64, f64) {
        let y = y - grab.1;
        let y = top.map_or(y, |top| y.min(top - height));
        ((x - grab.0).round(), y.round())
    }

    #[cfg(test)]
    mod tests {
        use super::origin;

        #[test]
        fn the_window_keeps_the_distance_it_was_held_at_on_any_screen() {
            let grab = (400.0, 12.0);
            // On one screen, and on another that lies far to the right and above.
            assert_eq!(origin(900.0, 500.0, grab, 800.0, None), (500.0, 488.0));
            assert_eq!(origin(4000.0, 2100.0, grab, 800.0, None), (3600.0, 2088.0));
        }

        #[test]
        fn the_window_lies_on_whole_points_whatever_the_pointer_does() {
            let (x, y) = origin(900.5, 500.25, (400.25, 12.5), 800.0, Some(2000.0));
            assert_eq!((x, y), (500.0, 488.0));
            assert_eq!((x.fract(), y.fract()), (0.0, 0.0));
        }

        #[test]
        fn the_top_stays_under_the_menu_bar() {
            // Room up to 1000, a window 800 high: its corner may not be above 200.
            let held = (400.0, 12.0);
            assert_eq!(origin(900.0, 1500.0, held, 800.0, Some(1000.0)).1, 200.0);
            assert_eq!(origin(900.0, 100.0, held, 800.0, Some(1000.0)).1, 88.0);
        }
    }
}
