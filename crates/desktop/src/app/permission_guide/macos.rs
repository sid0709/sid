//! What the guide asks of macOS about windows: where System Settings' window is and whether it is in front, the
//! screens' free areas, Sid's app bundle, and how the guide's own panel stands and looks. The drag is `drag.rs`.
#![allow(unexpected_cfgs)]

use std::{ffi::CStr, path::PathBuf};

use cocoa::{
    base::{BOOL, NO, YES, id, nil},
    foundation::{NSArray, NSAutoreleasePool, NSPoint, NSRect, NSSize, NSString},
};
use gpui::Window;
use objc::{class, msg_send, sel, sel_impl};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::place::Frame;

const SETTINGS_APP: &str = "com.apple.systempreferences";
/// `kCGWindowListOptionOnScreenOnly | kCGWindowListExcludeDesktopElements`.
const ON_SCREEN: u32 = 1 | 1 << 4;
/// A window of System Settings smaller than this is a sheet or a menu, not the one with the list.
const SMALLEST: (f64, f64) = (320., 240.);
/// AppKit's `NSWindowStyleMaskNonactivatingPanel`.
const NONACTIVATING_PANEL: u64 = 1 << 7;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGWindowOwnerPID: id;
    static kCGWindowLayer: id;
    static kCGWindowAlpha: id;
    static kCGWindowBounds: id;
    fn CGWindowListCopyWindowInfo(option: u32, relative_to: u32) -> id;
    fn CGRectMakeWithDictionaryRepresentation(dictionary: id, rect: *mut NSRect) -> bool;
}

pub(super) fn ns_string(text: &str) -> id {
    // SAFETY: a new string, handed to the autorelease pool of the main thread.
    unsafe { NSString::alloc(nil).init_str(text).autorelease() }
}

/// System Settings' window with the list: the largest of its windows on screen.
pub(super) fn settings_window() -> Option<Frame> {
    // SAFETY: AppKit and the window server on the main thread, where GPUI runs the app; the list the window server
    // copies is released here, the rest is autoreleased into the pool drained here.
    unsafe {
        let pool = NSAutoreleasePool::new(nil);
        let apps: id = msg_send![class!(NSRunningApplication),
            runningApplicationsWithBundleIdentifier: ns_string(SETTINGS_APP)];
        let pids: Vec<i32> = (0..NSArray::count(apps))
            .map(|index| msg_send![NSArray::objectAtIndex(apps, index), processIdentifier])
            .collect();
        let mut largest: Option<Frame> = None;
        let windows = if pids.is_empty() {
            nil
        } else {
            CGWindowListCopyWindowInfo(ON_SCREEN, 0)
        };
        if windows != nil {
            for index in 0..NSArray::count(windows) {
                let info = NSArray::objectAtIndex(windows, index);
                let pid: i32 = msg_send![value(info, kCGWindowOwnerPID), intValue];
                let layer: i64 = msg_send![value(info, kCGWindowLayer), longLongValue];
                let alpha = value(info, kCGWindowAlpha);
                let shown = alpha == nil || {
                    let alpha: f64 = msg_send![alpha, doubleValue];
                    alpha > 0.
                };
                let mut bounds = NSRect::new(NSPoint::new(0., 0.), NSSize::new(0., 0.));
                if !pids.contains(&pid)
                    || layer != 0
                    || !shown
                    || !CGRectMakeWithDictionaryRepresentation(
                        value(info, kCGWindowBounds),
                        &mut bounds,
                    )
                    || bounds.size.width < SMALLEST.0
                    || bounds.size.height < SMALLEST.1
                {
                    continue;
                }
                let frame = Frame {
                    x: bounds.origin.x,
                    y: bounds.origin.y,
                    width: bounds.size.width,
                    height: bounds.size.height,
                };
                if largest.is_none_or(|best| frame.width * frame.height > best.width * best.height)
                {
                    largest = Some(frame);
                }
            }
            let _: () = msg_send![windows, release];
        }
        pool.drain();
        largest
    }
}

/// SAFETY: `info` is a live dictionary of the window server's list.
unsafe fn value(info: id, key: id) -> id {
    unsafe { msg_send![info, objectForKey: key] }
}

/// The height of the primary screen: AppKit counts up from its bottom, the window server and GPUI down from its top.
fn primary_height() -> Option<f64> {
    // SAFETY: class messages to NSScreen on the main thread; nothing is retained.
    unsafe {
        let screens: id = msg_send![class!(NSScreen), screens];
        if screens == nil || NSArray::count(screens) == 0 {
            return None;
        }
        let frame: NSRect = msg_send![NSArray::objectAtIndex(screens, 0), frame];
        Some(frame.size.height)
    }
}

/// Every screen less its menu bar and Dock, from the top left of the primary screen.
pub(super) fn free_areas() -> Vec<Frame> {
    let Some(height) = primary_height() else {
        return Vec::new();
    };
    // SAFETY: as in `primary_height`.
    unsafe {
        let screens: id = msg_send![class!(NSScreen), screens];
        (0..NSArray::count(screens))
            .map(|index| {
                let free: NSRect = msg_send![NSArray::objectAtIndex(screens, index), visibleFrame];
                Frame {
                    x: free.origin.x,
                    y: height - (free.origin.y + free.size.height),
                    width: free.size.width,
                    height: free.size.height,
                }
            })
            .collect()
    }
}

pub(super) fn ns_view(window: &Window) -> Option<id> {
    let handle = HasWindowHandle::window_handle(window).ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return None;
    };
    Some(handle.ns_view.as_ptr().cast())
}

fn ns_window(window: &Window) -> Option<id> {
    let view = ns_view(window)?;
    // SAFETY: the window's own view, on the main thread, where GPUI runs the window's code.
    let ns_window: id = unsafe { msg_send![view, window] };
    (!ns_window.is_null()).then_some(ns_window)
}

/// A borderless panel (GPUI makes every window a titled one, and macOS would draw a titled window's glass backing and
/// shadow round the clear canvas) that stays up while System Settings is in front.
pub(super) fn dress(window: &Window) {
    if let Some(ns_window) = ns_window(window) {
        // SAFETY: a live window of the app's, on the main thread. The frame keeps its size.
        unsafe {
            let mask: u64 = msg_send![ns_window, styleMask];
            let _: () = msg_send![ns_window, setStyleMask: mask & NONACTIVATING_PANEL];
            let _: () = msg_send![ns_window, setHasShadow: NO];
            let _: () = msg_send![ns_window, setOpaque: NO];
            let clear: id = msg_send![class!(NSColor), clearColor];
            let _: () = msg_send![ns_window, setBackgroundColor: clear];
            let _: () = msg_send![ns_window, setHidesOnDeactivate: NO];
            // Unseen until System Settings is in front (`set_shown`).
            let _: () = msg_send![ns_window, setAlphaValue: 0.0f64];
        }
    }
}

/// Whether System Settings is the app in front, which the card goes with.
pub(super) fn settings_in_front() -> bool {
    // SAFETY: NSWorkspace on the main thread; what it returns is autoreleased into the pool drained here.
    unsafe {
        let pool = NSAutoreleasePool::new(nil);
        let workspace: id = msg_send![class!(NSWorkspace), sharedWorkspace];
        let front: id = msg_send![workspace, frontmostApplication];
        let identifier: id = msg_send![front, bundleIdentifier];
        let same = identifier != nil && {
            let same: BOOL = msg_send![identifier, isEqualToString: ns_string(SETTINGS_APP)];
            same == YES
        };
        pool.drain();
        same
    }
}

/// Shows the panel over System Settings, or takes it off the screen while another app is in front; never while Sid's
/// icon is carried from it.
pub(super) fn set_shown(window: &Window, shown: bool) {
    if super::drag::dragging() {
        return;
    }
    let Some(ns_window) = ns_window(window) else {
        return;
    };
    // SAFETY: as in `dress`. Neither call makes the panel key or brings Sid forward.
    unsafe {
        let visible: BOOL = msg_send![ns_window, isVisible];
        if shown {
            if visible != YES {
                let _: () = msg_send![ns_window, orderFrontRegardless];
            }
            let alpha: f64 = msg_send![ns_window, alphaValue];
            if alpha < 1. {
                let _: () = msg_send![ns_window, setAlphaValue: 1.0f64];
            }
        } else if visible == YES {
            let _: () = msg_send![ns_window, orderOut: nil];
        }
    }
}

/// Puts the window's top left at `x`, `y`, from the top left of the primary screen.
pub(super) fn move_to(window: &Window, (x, y): (f64, f64)) {
    let (Some(ns_window), Some(height)) = (ns_window(window), primary_height()) else {
        return;
    };
    // SAFETY: as in `dress`.
    unsafe {
        let frame: NSRect = msg_send![ns_window, frame];
        let origin = NSPoint::new(x, height - y - frame.size.height);
        if (frame.origin.x - origin.x).abs() > 0.5 || (frame.origin.y - origin.y).abs() > 0.5 {
            let _: () = msg_send![ns_window, setFrameOrigin: origin];
        }
    }
}

/// Sid's app bundle when it runs from one, which is what System Settings' list takes; a bare build has none.
pub(super) fn app_bundle() -> Option<PathBuf> {
    // SAFETY: the main bundle's path, an autoreleased string read at once.
    let path = unsafe {
        let bundle: id = msg_send![class!(NSBundle), mainBundle];
        let path: id = msg_send![bundle, bundlePath];
        if path == nil {
            return None;
        }
        CStr::from_ptr(NSString::UTF8String(path))
            .to_str()
            .ok()?
            .to_owned()
    };
    path.ends_with(".app").then(|| PathBuf::from(path))
}
