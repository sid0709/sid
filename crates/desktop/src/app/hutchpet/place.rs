//! Where the sloth's window stands, how big it is, how AppKit shows it (bare, over every app), and how it follows the
//! pointer when dragged.

use browser_core::PetSize;
use gpui::{App, Bounds, Pixels, Point, Size, Window, point, px, size};

/// Room between the sloth and the edges of the screen's free area.
const MARGIN: f32 = 16.;

/// The sloth's height on screen, in points. Its canvas is 256 px tall, so a Retina screen draws the medium sloth
/// pixel for pixel; the large one is drawn a quarter bigger than its pictures.
pub(super) fn height(size: PetSize) -> f32 {
    match size {
        PetSize::Small => 96.,
        PetSize::Medium => 128.,
        PetSize::Large => 160.,
    }
}

/// The window's size at `height`. It is as wide as the wider of the two characters' canvases, so a change of
/// character keeps it as it is (the narrower sloth stands in the middle, its feet on the same line).
fn size_at(height: f32) -> Size<Pixels> {
    let aspect = [hutchpet::Character::Male, hutchpet::Character::Female]
        .map(|character| {
            let (width, height) = character.canvas();
            width as f32 / height as f32
        })
        .into_iter()
        .fold(1., f32::max);
    size(px(height * aspect), px(height))
}

/// The window's bounds at `height`: where the person left it, else at the bottom right of the main screen's free
/// area.
pub(super) fn bounds(origin: Option<Point<Pixels>>, height: f32, cx: &App) -> Bounds<Pixels> {
    let size = size_at(height);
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

/// The window's frame at `height`, its feet on the same line and its middle where it was: a sloth grows up and to
/// both sides. False where Sid cannot change a window's frame (macOS and Windows can).
pub(super) fn resize(window: &Window, height: f32) -> bool {
    let now = Bounds::new(origin(window), window.bounds().size);
    set_bounds(window, grown(now, size_at(height)))
}

/// `now` at `size`, its bottom and its middle where they are.
fn grown(now: Bounds<Pixels>, size: Size<Pixels>) -> Bounds<Pixels> {
    let origin = point(
        now.origin.x + (now.size.width - size.width) / 2.,
        now.origin.y + now.size.height - size.height,
    );
    Bounds::new(origin, size)
}

/// Gives the window these bounds, from the primary screen's top left as GPUI opens windows. False where Sid cannot
/// (macOS and Windows can).
#[cfg(target_os = "macos")]
pub(super) fn set_bounds(window: &Window, bounds: Bounds<Pixels>) -> bool {
    macos::set_frame(window, bounds)
}

#[cfg(target_os = "windows")]
pub(super) fn set_bounds(window: &Window, bounds: Bounds<Pixels>) -> bool {
    win32::set_frame(window, bounds)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub(super) fn set_bounds(_window: &Window, _bounds: Bounds<Pixels>) -> bool {
    false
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

/// The main screen less the menu bar and the Dock (or the taskbar), from the top left of the primary screen, as GPUI
/// places windows.
fn free_area(cx: &App) -> Bounds<Pixels> {
    #[cfg(target_os = "macos")]
    if let Some(area) = macos::free_area() {
        return area;
    }
    #[cfg(target_os = "windows")]
    if let Some(area) = win32::free_area(cx) {
        return area;
    }
    cx.primary_display().map_or_else(
        || Bounds::new(point(px(0.), px(0.)), size(px(1440.), px(900.))),
        |display| display.bounds(),
    )
}

/// A drag of the window under way: where the pointer and the window stood when the button went down. Sid moves the
/// window itself while the button is down, because GPUI moves no window on macOS (`Window::start_window_move` does
/// nothing there), nor a popup on Windows.
#[cfg_attr(not(any(target_os = "macos", target_os = "windows")), allow(dead_code))]
pub(super) struct Drag {
    /// The pointer on the screen, in AppKit's points (up from the bottom left of the primary screen).
    #[cfg(target_os = "macos")]
    pointer: (f64, f64),
    /// The window's bottom-left corner, in the same points.
    #[cfg(target_os = "macos")]
    frame: (f64, f64),
    /// The pointer on the screen, in physical pixels.
    #[cfg(target_os = "windows")]
    pointer: (i32, i32),
    /// Where the window stood, in the same pixels.
    #[cfg(target_os = "windows")]
    frame: platform_windows::panel::Rect,
}

impl Drag {
    /// A drag from where the pointer is now, where Sid can move the window itself (macOS and Windows).
    #[cfg(target_os = "macos")]
    pub(super) fn begin(window: &Window) -> Option<Self> {
        Some(Self {
            pointer: macos::pointer().0,
            frame: macos::frame_origin(window)?,
        })
    }

    #[cfg(target_os = "windows")]
    pub(super) fn begin(window: &Window) -> Option<Self> {
        let handle = crate::app::hwnd::of(window).ok()?;
        Some(Self {
            pointer: platform_windows::panel::pointer().ok()?.0,
            frame: platform_windows::panel::frame(handle).ok()?,
        })
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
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

    #[cfg(target_os = "windows")]
    pub(super) fn follow(&self, window: &Window) -> bool {
        let (Ok(((x, y), down)), Ok(handle)) = (
            platform_windows::panel::pointer(),
            crate::app::hwnd::of(window),
        ) else {
            return false;
        };
        let moved = platform_windows::panel::Rect {
            left: self.frame.left + x - self.pointer.0,
            top: self.frame.top + y - self.pointer.1,
            ..self.frame
        };
        platform_windows::panel::place(handle, moved, false).is_ok() && down
    }

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    pub(super) fn follow(&self, _window: &Window) -> bool {
        false
    }
}

#[cfg(target_os = "windows")]
mod win32 {
    use gpui::{App, Bounds, Pixels, Window, point, size};
    use platform_windows::panel::{self, Rect};

    /// The part of the primary screen `screen` that the taskbar leaves free. GPUI measures a
    /// screen in logical pixels and Windows in physical ones: the free part is taken as a share.
    fn free_part(screen: Bounds<Pixels>) -> Bounds<Pixels> {
        let Ok(monitor) = panel::primary_monitor() else {
            return screen;
        };
        let (whole, work) = (monitor.whole, monitor.work);
        if whole.width <= 0 || whole.height <= 0 {
            return screen;
        }
        let across = |length: i32| screen.size.width * (length as f32 / whole.width as f32);
        let down = |length: i32| screen.size.height * (length as f32 / whole.height as f32);
        Bounds::new(
            point(
                screen.origin.x + across(work.left - whole.left),
                screen.origin.y + down(work.top - whole.top),
            ),
            size(across(work.width), down(work.height)),
        )
    }

    /// The free part of the primary screen.
    pub(super) fn free_area(cx: &App) -> Option<Bounds<Pixels>> {
        cx.primary_display()
            .map(|display| free_part(display.bounds()))
    }

    /// Gives the window `bounds`, in GPUI's logical pixels of the screen it is on.
    pub(super) fn set_frame(window: &Window, bounds: Bounds<Pixels>) -> bool {
        let Ok(handle) = crate::app::hwnd::of(window) else {
            return false;
        };
        let scale = window.scale_factor();
        let pixels = |length: Pixels| (f32::from(length) * scale).round() as i32;
        let rect = Rect {
            left: pixels(bounds.origin.x),
            top: pixels(bounds.origin.y),
            width: pixels(bounds.size.width).max(1),
            height: pixels(bounds.size.height).max(1),
        };
        panel::place(handle, rect, false).is_ok()
    }
}

#[cfg(target_os = "macos")]
mod macos {
    #![allow(unexpected_cfgs)]

    use cocoa::{
        base::{NO, YES, id, nil},
        foundation::{NSArray, NSPoint, NSRect, NSSize},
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

    /// Gives the window `bounds`, turned from GPUI's top-left origin to AppKit's bottom-left one.
    pub(super) fn set_frame(window: &Window, bounds: Bounds<Pixels>) -> bool {
        let (Some(ns_window), Some(height)) = (ns_window(window), primary_height()) else {
            return false;
        };
        let (width, tall) = (
            f64::from(f32::from(bounds.size.width)),
            f64::from(f32::from(bounds.size.height)),
        );
        let frame = NSRect::new(
            NSPoint::new(
                f64::from(f32::from(bounds.origin.x)),
                height - f64::from(f32::from(bounds.origin.y)) - tall,
            ),
            NSSize::new(width, tall),
        );
        // SAFETY: as in `frame_origin`. GPUI hears of the new size from AppKit and draws the sloth to fill it.
        unsafe {
            let _: () = msg_send![ns_window, setFrame: frame display: YES];
        }
        true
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_size_is_taller_than_the_last_and_the_medium_one_is_pixel_for_pixel() {
        let heights = PetSize::OPTIONS.map(|(size, _, _)| height(size));
        assert!(heights.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(height(PetSize::Medium), 128.);
    }

    #[test]
    fn a_resized_sloth_keeps_its_feet_on_the_same_line_and_its_middle_where_it_was() {
        let now = Bounds::new(point(px(100.), px(200.)), size(px(120.), px(128.)));
        let bigger = grown(now, size(px(150.), px(160.)));
        assert_eq!(bigger.bottom(), now.bottom());
        assert_eq!(bigger.center().x, now.center().x);
        let smaller = grown(now, size(px(90.), px(96.)));
        assert_eq!(smaller.bottom(), now.bottom());
        assert_eq!(smaller.center().x, now.center().x);
    }
}
