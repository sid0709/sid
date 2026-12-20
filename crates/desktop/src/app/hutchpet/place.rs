//! Where the sloth's window stands, how big it is, how AppKit shows it (bare, over every app), and how it follows the
//! pointer when dragged.

use gpui::{App, Bounds, Pixels, Point, Window, point, px, size};

/// The sloth's height on screen, in points. Its canvas is 256 px tall, so a Retina screen draws it pixel for pixel.
const HEIGHT: f32 = 128.;
/// Room between the sloth and the edges of the screen's free area.
const MARGIN: f32 = 16.;

/// The window's bounds: where the person left it, else at the bottom right of the main screen's free area. It is as
/// wide as the wider of the two characters' canvases, so a change of character keeps it as it is (the narrower
/// sloth stands in the middle, its feet on the same line).
pub(super) fn bounds(origin: Option<Point<Pixels>>, cx: &App) -> Bounds<Pixels> {
    let aspect = [hutchpet::Character::Male, hutchpet::Character::Female]
        .map(|character| {
            let (width, height) = character.canvas();
            width as f32 / height as f32
        })
        .into_iter()
        .fold(1., f32::max);
    let size = size(px(HEIGHT * aspect), px(HEIGHT));
    let origin = origin.unwrap_or_else(|| {
        let area = free_area(cx);
        point(
            area.right() - size.width - px(MARGIN),
            area.bottom() - size.height - px(MARGIN),
        )
    });
    Bounds::new(origin, size)
}

/// Where the window's top left stands now, as `bounds` takes it, to open the window there again.
pub(super) fn origin(window: &Window) -> Point<Pixels> {
    #[cfg(target_os = "macos")]
    if let Some(origin) = macos::top_left(window) {
        return origin;
    }
    window.bounds().origin
}

/// Keeps the window up while another app is in front: AppKit hides a panel then, by default, and the sloth is there
/// for the person who works elsewhere.
pub(super) fn keep_up(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::keep_up(window);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// Takes the window's frame away, so only the sloth shows: GPUI makes every window a titled one, even one without a
/// title bar, and macOS draws a titled window's rounded glass backing and its shadow behind the clear canvas.
pub(super) fn bare(window: &Window) {
    #[cfg(target_os = "macos")]
    macos::bare(window);
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}

/// The main screen less the menu bar and the Dock, from the top left of the primary screen, as GPUI places windows.
fn free_area(cx: &App) -> Bounds<Pixels> {
    #[cfg(target_os = "macos")]
    if let Some(area) = macos::free_area() {
        return area;
    }
    cx.primary_display().map_or_else(
        || Bounds::new(point(px(0.), px(0.)), size(px(1440.), px(900.))),
        |display| display.bounds(),
    )
}

/// A drag of the window under way: where the pointer and the window stood when the button went down. Sid moves the
/// window itself while the button is down, because GPUI moves no window on macOS (`Window::start_window_move` does
/// nothing there).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(super) struct Drag {
    /// The pointer on the screen, in AppKit's points (up from the bottom left of the primary screen).
    #[cfg(target_os = "macos")]
    pointer: (f64, f64),
    /// The window's bottom-left corner, in the same points.
    #[cfg(target_os = "macos")]
    frame: (f64, f64),
}

impl Drag {
    /// A drag from where the pointer is now, where Sid can move the window itself (macOS).
    #[cfg(target_os = "macos")]
    pub(super) fn begin(window: &Window) -> Option<Self> {
        Some(Self {
            pointer: macos::pointer().0,
            frame: macos::frame_origin(window)?,
        })
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn begin(_window: &Window) -> Option<Self> {
        None
    }

    /// Moves the window by as far as the pointer went; false once the main button is up.
    #[cfg(target_os = "macos")]
    pub(super) fn follow(&self, window: &Window) -> bool {
        let ((x, y), down) = macos::pointer();
        macos::move_to(
            window,
            self.frame.0 + x - self.pointer.0,
            self.frame.1 + y - self.pointer.1,
        );
        down
    }

    #[cfg(not(target_os = "macos"))]
    pub(super) fn follow(&self, _window: &Window) -> bool {
        false
    }
}

#[cfg(target_os = "macos")]
mod macos {
    #![allow(unexpected_cfgs)]

    use cocoa::{
        base::{NO, id, nil},
        foundation::{NSArray, NSPoint, NSRect},
    };
    use gpui::{Bounds, Pixels, Point, Window, point, px, size};
    use objc::{class, msg_send, sel, sel_impl};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    /// The height of the primary screen (the one with the menu bar): AppKit counts up from its bottom, GPUI down from
    /// its top.
    fn primary_height() -> Option<f64> {
        // SAFETY: class messages to NSScreen on the main thread, which GPUI runs the app on; nothing is retained.
        unsafe {
            let screens: id = msg_send![class!(NSScreen), screens];
            if screens == nil || NSArray::count(screens) == 0 {
                return None;
            }
            let primary: id = NSArray::objectAtIndex(screens, 0);
            let frame: NSRect = msg_send![primary, frame];
            Some(frame.size.height)
        }
    }

    /// The visible frame of the screen with the keyboard, turned from AppKit's bottom-left origin to GPUI's.
    pub(super) fn free_area() -> Option<Bounds<Pixels>> {
        let height = primary_height()?;
        // SAFETY: as in `primary_height`.
        let free: NSRect = unsafe {
            let main: id = msg_send![class!(NSScreen), mainScreen];
            if main == nil {
                return None;
            }
            msg_send![main, visibleFrame]
        };
        let top = height - (free.origin.y + free.size.height);
        Some(Bounds::new(
            point(px(free.origin.x as f32), px(top as f32)),
            size(px(free.size.width as f32), px(free.size.height as f32)),
        ))
    }

    /// The pointer on the screen, in AppKit's points, and whether the main button is down.
    pub(super) fn pointer() -> ((f64, f64), bool) {
        // SAFETY: class messages to NSEvent on the main thread; they return plain values.
        unsafe {
            let at: NSPoint = msg_send![class!(NSEvent), mouseLocation];
            let buttons: u64 = msg_send![class!(NSEvent), pressedMouseButtons];
            ((at.x, at.y), buttons & 1 == 1)
        }
    }

    fn ns_window(window: &Window) -> Option<id> {
        let handle = HasWindowHandle::window_handle(window).ok()?;
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return None;
        };
        // SAFETY: the window's own view, on the main thread, where GPUI runs the window's code.
        let ns_window: id = unsafe {
            let view: id = handle.ns_view.as_ptr().cast();
            msg_send![view, window]
        };
        (!ns_window.is_null()).then_some(ns_window)
    }

    /// The window's bottom-left corner, in AppKit's points.
    pub(super) fn frame_origin(window: &Window) -> Option<(f64, f64)> {
        let ns_window = ns_window(window)?;
        // SAFETY: a live window of the app's, on the main thread.
        let frame: NSRect = unsafe { msg_send![ns_window, frame] };
        Some((frame.origin.x, frame.origin.y))
    }

    /// Puts the window's bottom-left corner at `x`, `y`, in AppKit's points.
    pub(super) fn move_to(window: &Window, x: f64, y: f64) {
        if let Some(ns_window) = ns_window(window) {
            // SAFETY: as in `frame_origin`.
            unsafe {
                let _: () = msg_send![ns_window, setFrameOrigin: NSPoint::new(x, y)];
            }
        }
    }

    /// The window's top left, from the primary screen's top left, as GPUI opens windows.
    pub(super) fn top_left(window: &Window) -> Option<Point<Pixels>> {
        let ns_window = ns_window(window)?;
        let height = primary_height()?;
        // SAFETY: as in `frame_origin`.
        let frame: NSRect = unsafe { msg_send![ns_window, frame] };
        Some(point(
            px(frame.origin.x as f32),
            px((height - frame.origin.y - frame.size.height) as f32),
        ))
    }

    /// AppKit's `NSWindowStyleMaskNonactivatingPanel`: a press on the panel leaves the app in front where it is.
    const NONACTIVATING_PANEL: u64 = 1 << 7;

    /// A borderless panel (no title bar, rounded corners, glass or edge) with no shadow over a clear background.
    pub(super) fn bare(window: &Window) {
        if let Some(ns_window) = ns_window(window) {
            // SAFETY: as in `frame_origin`. The frame stays the same size: the content already filled it.
            unsafe {
                let mask: u64 = msg_send![ns_window, styleMask];
                let _: () = msg_send![ns_window, setStyleMask: mask & NONACTIVATING_PANEL];
                let _: () = msg_send![ns_window, setHasShadow: NO];
                let _: () = msg_send![ns_window, setOpaque: NO];
                let clear: id = msg_send![class!(NSColor), clearColor];
                let _: () = msg_send![ns_window, setBackgroundColor: clear];
            }
        }
    }

    pub(super) fn keep_up(window: &Window) {
        if let Some(ns_window) = ns_window(window) {
            // SAFETY: as in `frame_origin`.
            unsafe {
                let _: () = msg_send![ns_window, setHidesOnDeactivate: NO];
            }
        }
    }
}
