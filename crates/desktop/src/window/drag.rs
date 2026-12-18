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
//! from the pointer for as long as the button is down: once a frame of the display the window is
//! on, from a display link. A timer that kept to no display moved the window by uneven steps on a
//! 120 Hz screen, one frame one step and the next two, and the window shook under the pointer.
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

/// A press on a handle: the window follows the pointer, or zooms when pressed twice. Full Agent's top bar, which
/// knows nothing of the window, is given this for its empty places (`window/panes.rs`).
pub(crate) fn press(event: &MouseDownEvent, window: &mut Window, _: &mut App) {
    if event.click_count >= 2 {
        // The first press of the two began a drag; the window it held is about to change size.
        #[cfg(target_os = "macos")]
        macos::cancel();
        window.titlebar_double_click();
    } else {
        note("a handle began moving the window");
        begin(window);
    }
}

/// Says in the diagnostics log that the window is being moved, or that it was told to stay put,
/// for the first few times in a run: what moved a window that should not have moved is told by
/// whether this line is there while a tab is dragged.
pub(crate) fn note(what: &str) {
    use std::sync::atomic::{AtomicUsize, Ordering};

    static LINES: AtomicUsize = AtomicUsize::new(0);
    if LINES.fetch_add(1, Ordering::Relaxed) < 80 {
        engine_cef::diagnostic("window", what);
    }
}

/// A press on something that is not a handle, a tab above all, is no move of the window: if a
/// handle began one, it ends here, and the system is told that the window stays where it is.
pub(crate) fn hold(window: &Window) {
    #[cfg(target_os = "macos")]
    {
        macos::cancel();
        macos::pin(window);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// Takes from the system the right to move the window by what is pressed in it. The window moves
/// by its handles, which Sid follows to the pointer itself (`setFrameOrigin:`, which this does
/// not stop); a press on a tab, the address bar or a page is never to take the window along,
/// whatever AppKit makes of the strip across the top of a window with a transparent title bar.
/// Asking the window's view not to pass a press on (`adopt`) was not enough to keep tabs from
/// moving the window: the window's own content view lies under it.
pub(crate) fn pin(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::pin(window);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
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

    use std::{
        cell::RefCell,
        sync::{Mutex, Once, OnceLock},
    };

    use cocoa::{
        base::{id, nil},
        foundation::{NSPoint, NSRect},
    };
    use gpui::Window;
    use objc::{
        class,
        declare::ClassDecl,
        msg_send,
        runtime::{BOOL, Class, Imp, NO, Object, Sel, YES, class_addMethod, object_getClass},
        sel, sel_impl,
    };
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    #[link(name = "Foundation", kind = "framework")]
    unsafe extern "C" {
        static NSRunLoopCommonModes: id;
    }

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

    /// Tells the window that the user cannot move it by pressing in it and dragging. It moves by
    /// `setFrameOrigin:` all the same.
    pub(super) fn pin(window: &Window) {
        let Some(view) = view(window) else {
            return;
        };
        // SAFETY: The window's own view, on the main thread; `window` is nil only before the view
        // is in one.
        unsafe {
            let ns_window: id = msg_send![view, window];
            if !ns_window.is_null() {
                let _: () = msg_send![ns_window, setMovable: NO];
            }
        }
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

    /// How often the window follows the pointer where the system has no display link (before
    /// macOS 14): as often as a fast display shows a frame.
    const TIMER_INTERVAL: f64 = 1.0 / 120.0;

    /// `CAFrameRateRange`: the rates a display link may run at, in frames a second.
    #[repr(C)]
    struct FrameRateRange {
        minimum: f32,
        maximum: f32,
        preferred: f32,
    }

    /// A drag of a window by one of its handles, from the press to the release of the button.
    struct Drag {
        /// The window, retained until the drag ends.
        window: id,
        /// How far the pointer was from the window's corner when it was pressed.
        grab: (f64, f64),
        /// Where the pointer was pressed. The window stays put until the pointer leaves it, so
        /// that a click, and the first press of a double click, does not move it.
        press: (f64, f64),
        /// The pointer has left where it was pressed.
        moving: bool,
        /// The display link, or before macOS 14 the timer, that moves the window; retained.
        clock: id,
    }

    thread_local! {
        /// The drag going on. There is one pointer, so there is one drag at most.
        static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
    }

    /// Starts moving the window with the pointer, for the press that is being handled.
    ///
    /// The window is not moved here but once a frame of the display it is on, where the display
    /// link calls [`tick`], until the button is let go. Each frame then takes one step, the
    /// pointer's way since the frame before, and the window keeps to the pointer.
    pub(super) fn begin(window: &Window) {
        cancel();
        let Some(ns_view) = view(window) else {
            return;
        };
        // SAFETY: This runs in the handling of a press, on the main thread, with the window's own
        // view. The window is retained for as long as the drag holds it.
        unsafe {
            let ns_window: id = msg_send![ns_view, window];
            if ns_window.is_null() {
                return;
            }
            let frame: NSRect = msg_send![ns_window, frame];
            let press = pointer();
            let clock = clock(ns_window);
            if clock.is_null() {
                return;
            }
            let _: id = msg_send![ns_window, retain];
            DRAG.set(Some(Drag {
                window: ns_window,
                grab: (press.x - frame.origin.x, press.y - frame.origin.y),
                press: (press.x, press.y),
                moving: false,
                clock,
            }));
        }
    }

    /// Ends the drag going on, if there is one.
    pub(super) fn cancel() {
        if let Some(drag) = DRAG.take() {
            // SAFETY: On the main thread, with the clock and the window the drag retained.
            unsafe { end(drag) };
        }
    }

    /// Stops the drag's clock and lets go of what it held. They are let go of when the current
    /// autorelease pool drains, not at once: this may run inside the clock's own call.
    unsafe fn end(drag: Drag) {
        unsafe {
            let _: () = msg_send![drag.clock, invalidate];
            let _: id = msg_send![drag.clock, autorelease];
            let _: id = msg_send![drag.window, autorelease];
        }
    }

    /// One frame of a drag: the window goes where the pointer wants it, or the drag ends with the
    /// release of the button.
    extern "C" fn tick(_: &Object, _: Sel, _: id) {
        if !left_button_down() {
            cancel();
            return;
        }
        // SAFETY: The display link and the timer call on the main thread, from its run loop,
        // outside the handling of any event; the window is the drag's, which retains it.
        unsafe {
            let pointer = pointer();
            let held = DRAG.with_borrow_mut(|drag| {
                let drag = drag.as_mut()?;
                drag.moving = drag.moving || drag.press != (pointer.x, pointer.y);
                drag.moving.then_some((drag.window, drag.grab))
            });
            if let Some((ns_window, grab)) = held {
                follow(ns_window, pointer, grab);
            }
        }
    }

    /// The object the display link and the timer call. It lives as long as Sid.
    fn target() -> id {
        static TARGET: OnceLock<usize> = OnceLock::new();
        *TARGET.get_or_init(|| {
            let mut class = ClassDecl::new("SidWindowDragClock", class!(NSObject))
                .expect("Sid registers its window drag clock class once");
            // SAFETY: The method takes the display link or the timer that calls it, an object.
            unsafe {
                class.add_method(sel!(tick:), tick as extern "C" fn(&Object, Sel, id));
            }
            let class = class.register();
            // SAFETY: A new object of a class just registered; it is never released.
            let target: id = unsafe { msg_send![class, new] };
            target as usize
        }) as id
    }

    /// What moves the window: a display link, which calls once a frame of the display the window
    /// is on and goes with the window to another display, or before macOS 14, which has none, a
    /// timer. Retained; nil if neither could be made.
    unsafe fn clock(ns_window: id) -> id {
        unsafe {
            let target = target();
            let action = sel!(tick:);
            let run_loop: id = msg_send![class!(NSRunLoop), mainRunLoop];
            let has_link: BOOL =
                msg_send![ns_window, respondsToSelector: sel!(displayLinkWithTarget:selector:)];
            if has_link == YES {
                let link: id = msg_send![ns_window, displayLinkWithTarget: target selector: action];
                if !link.is_null() {
                    let has_range: BOOL =
                        msg_send![link, respondsToSelector: sel!(setPreferredFrameRateRange:)];
                    if has_range == YES {
                        // As fast as the fastest display: a ProMotion screen may otherwise show
                        // the window at half its rate while the pointer moves at the full one.
                        let fastest = fastest_display() as f32;
                        let range = FrameRateRange {
                            minimum: 30.0_f32.min(fastest),
                            maximum: fastest,
                            preferred: fastest,
                        };
                        let _: () = msg_send![link, setPreferredFrameRateRange: range];
                    }
                    let _: () =
                        msg_send![link, addToRunLoop: run_loop forMode: NSRunLoopCommonModes];
                    let _: id = msg_send![link, retain];
                    return link;
                }
            }
            let timer: id = msg_send![class!(NSTimer),
                timerWithTimeInterval: TIMER_INTERVAL
                target: target
                selector: action
                userInfo: nil
                repeats: YES];
            if timer.is_null() {
                return nil;
            }
            let _: () = msg_send![run_loop, addTimer: timer forMode: NSRunLoopCommonModes];
            let _: id = msg_send![timer, retain];
            timer
        }
    }

    /// The most frames a second any display shows, and 60 where none says.
    unsafe fn fastest_display() -> isize {
        unsafe {
            let screens: id = msg_send![class!(NSScreen), screens];
            let count: usize = msg_send![screens, count];
            let mut fastest = 60;
            for index in 0..count {
                let screen: id = msg_send![screens, objectAtIndex: index];
                let says: BOOL =
                    msg_send![screen, respondsToSelector: sel!(maximumFramesPerSecond)];
                if says == YES {
                    let rate: isize = msg_send![screen, maximumFramesPerSecond];
                    fastest = fastest.max(rate);
                }
            }
            fastest
        }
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

    /// Puts the window where the pointer is, the same distance from it as when it was pressed.
    unsafe fn follow(ns_window: id, pointer: NSPoint, grab: (f64, f64)) {
        unsafe {
            let frame: NSRect = msg_send![ns_window, frame];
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
