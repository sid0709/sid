//! The macOS side of holding ⌘Q: the key as the keyboard has it, the notice in the middle of the
//! screen, and the windows hidden once the hold is long enough.
#![allow(unexpected_cfgs)]

use std::cell::RefCell;

use cocoa::{
    base::{NO, YES, id, nil},
    foundation::{NSPoint, NSRect, NSSize, NSString},
};
use objc::{class, msg_send, rc::StrongPtr, sel, sel_impl};

/// `NSEventTypeKeyDown`.
const KEY_DOWN: u64 = 10;
/// `NSEventModifierFlagCommand`, the same bit as `kCGEventFlagMaskCommand`.
const COMMAND: u64 = 1 << 20;
/// `kCGEventSourceStateCombinedSessionState`.
const COMBINED_SESSION: i32 = 0;
/// `NSPopUpMenuWindowLevel`: above the pages' own windows.
const LEVEL: i64 = 101;
/// `NSWindowStyleMaskNonactivatingPanel`: the notice never takes the keyboard.
const NON_ACTIVATING: u64 = 1 << 7;
/// `NSWindowCollectionBehaviorCanJoinAllSpaces` and `FullScreenAuxiliary`.
const EVERY_SPACE: u64 = 1 | (1 << 8);
/// `NSVisualEffectMaterialHUDWindow`, behind the window, always active.
const HUD: i64 = 13;
/// `NSTextAlignmentCenter` on the Mac.
const CENTER: i64 = 2;
/// `NSAccessibilityPriorityHigh`.
const PRIORITY_HIGH: i64 = 90;
const WIDTH: f64 = 340.;
const HEIGHT: f64 = 72.;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
    fn CGEventSourceFlagsState(state: i32) -> u64;
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    fn NSAccessibilityPostNotificationWithUserInfo(element: id, notification: id, info: id);
}

struct Notice {
    panel: StrongPtr,
    label: StrongPtr,
}

thread_local! {
    /// The notice, made the first time and kept.
    static NOTICE: RefCell<Option<Notice>> = const { RefCell::new(None) };
    /// The windows hidden for the quit, with how see-through each was, to put back if Sid did not
    /// quit after all.
    static HIDDEN: RefCell<Vec<(usize, f64)>> = const { RefCell::new(Vec::new()) };
}

/// The key of the Quit being handled when it came from ⌘ and a key on the keyboard (Q on most
/// layouts, wherever the layout has it), none when the menu was used.
pub(super) fn quit_key() -> Option<u16> {
    // SAFETY: AppKit's current event, read on the main thread while it is handled.
    unsafe {
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let event: id = msg_send![app, currentEvent];
        if event.is_null() {
            return None;
        }
        let kind: u64 = msg_send![event, type];
        let flags: u64 = msg_send![event, modifierFlags];
        if kind != KEY_DOWN || flags & COMMAND == 0 {
            return None;
        }
        let key: u16 = msg_send![event, keyCode];
        Some(key)
    }
}

/// Whether `key` and ⌘ are down now, as the keyboard has them, whichever window has the keys.
pub(super) fn keys_down(key: u16) -> (bool, bool) {
    // SAFETY: Plain reads of the keyboard's state.
    unsafe {
        (
            CGEventSourceKeyState(COMBINED_SESSION, key),
            CGEventSourceFlagsState(COMBINED_SESSION) & COMMAND != 0,
        )
    }
}

/// Shows the notice in the middle of the screen the person works on, and says it to VoiceOver,
/// which reads nothing of a window without a frame by itself.
pub(super) fn show_notice(text: &str) {
    NOTICE.with_borrow_mut(|notice| {
        // SAFETY: AppKit on the main thread. The panel and its label are kept for the app's life.
        unsafe {
            let notice = notice.get_or_insert_with(|| make());
            place(notice, text);
            let _: () = msg_send![*notice.panel, setAlphaValue: 1.0f64];
            let _: () = msg_send![*notice.panel, orderFrontRegardless];
            announce(text);
        }
    });
}

/// Fades the notice out; it stays ordered in, see-through, for the next time.
pub(super) fn fade_notice() {
    NOTICE.with_borrow(|notice| {
        if let Some(notice) = notice {
            // SAFETY: The kept panel, on the main thread.
            unsafe {
                let animator: id = msg_send![*notice.panel, animator];
                let _: () = msg_send![animator, setAlphaValue: 0.0f64];
            }
        }
    });
}

/// Makes every window of Sid but the notice see-through, at once or fading, and keeps the pages'
/// windows so. Sid stays the app in front, so the held keys still come to it.
pub(super) fn hide_windows(fade: bool) {
    engine_cef::hide_page_windows(true);
    let notice = NOTICE.with_borrow(|notice| notice.as_ref().map(|notice| *notice.panel as usize));
    HIDDEN.with_borrow_mut(|hidden| {
        // SAFETY: The app's own windows, on the main thread.
        unsafe {
            for window in windows() {
                if Some(window as usize) == notice {
                    continue;
                }
                let alpha: f64 = msg_send![window, alphaValue];
                if !hidden.iter().any(|(kept, _)| *kept == window as usize) {
                    hidden.push((window as usize, alpha));
                }
                let target: id = if fade {
                    msg_send![window, animator]
                } else {
                    window
                };
                let _: () = msg_send![target, setAlphaValue: 0.0f64];
            }
        }
    });
}

/// Puts back the windows `hide_windows` hid, those that are still there.
pub(super) fn show_windows() {
    engine_cef::hide_page_windows(false);
    let hidden = HIDDEN.with_borrow_mut(std::mem::take);
    // SAFETY: Only windows the app still has are touched, on the main thread.
    unsafe {
        for window in windows() {
            if let Some((_, alpha)) = hidden.iter().find(|(kept, _)| *kept == window as usize) {
                let _: () = msg_send![window, setAlphaValue: *alpha];
            }
        }
    }
}

unsafe fn windows() -> Vec<id> {
    unsafe {
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let windows: id = msg_send![app, windows];
        let count: usize = msg_send![windows, count];
        (0..count)
            .map(|index| msg_send![windows, objectAtIndex: index])
            .collect()
    }
}

unsafe fn make() -> Notice {
    unsafe {
        let frame = NSRect::new(NSPoint::new(0., 0.), NSSize::new(WIDTH, HEIGHT));
        let panel: id = msg_send![class!(NSPanel), alloc];
        // Borderless and non-activating, buffered.
        let panel: id = msg_send![panel, initWithContentRect: frame styleMask: NON_ACTIVATING backing: 2u64 defer: NO];
        let clear: id = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![panel, setOpaque: NO];
        let _: () = msg_send![panel, setBackgroundColor: clear];
        let _: () = msg_send![panel, setHasShadow: YES];
        let _: () = msg_send![panel, setIgnoresMouseEvents: YES];
        let _: () = msg_send![panel, setLevel: LEVEL];
        let _: () = msg_send![panel, setReleasedWhenClosed: NO];
        let _: () = msg_send![panel, setHidesOnDeactivate: NO];
        let _: () = msg_send![panel, setCollectionBehavior: EVERY_SPACE];
        let dark: id =
            msg_send![class!(NSAppearance), appearanceNamed: string("NSAppearanceNameDarkAqua")];
        let _: () = msg_send![panel, setAppearance: dark];
        let effect: id = msg_send![class!(NSVisualEffectView), alloc];
        let effect: id = msg_send![effect, initWithFrame: frame];
        let _: () = msg_send![effect, setMaterial: HUD];
        let _: () = msg_send![effect, setBlendingMode: 0i64];
        let _: () = msg_send![effect, setState: 1i64];
        let _: () = msg_send![effect, setWantsLayer: YES];
        let layer: id = msg_send![effect, layer];
        let _: () = msg_send![layer, setCornerRadius: 14.0f64];
        let _: () = msg_send![layer, setMasksToBounds: YES];
        let _: () = msg_send![panel, setContentView: effect];
        let _: () = msg_send![effect, release];
        let label: id = msg_send![class!(NSTextField), labelWithString: string("")];
        // NSFontWeightMedium.
        let font: id = msg_send![class!(NSFont), systemFontOfSize: 20.0f64 weight: 0.23f64];
        let _: () = msg_send![label, setFont: font];
        let _: () = msg_send![label, setAlignment: CENTER];
        let _: () = msg_send![effect, addSubview: label];
        Notice {
            panel: StrongPtr::new(panel),
            label: StrongPtr::retain(label),
        }
    }
}

/// Sizes the notice to its text and centres it on the screen of the window in front.
unsafe fn place(notice: &Notice, text: &str) {
    unsafe {
        let _: () = msg_send![*notice.label, setStringValue: string(text)];
        let _: () = msg_send![*notice.label, sizeToFit];
        let label: NSRect = msg_send![*notice.label, frame];
        let width = (label.size.width + 60.).max(WIDTH);
        let screen: id = msg_send![class!(NSScreen), mainScreen];
        let area: NSRect = if screen.is_null() {
            NSRect::new(NSPoint::new(0., 0.), NSSize::new(width, HEIGHT))
        } else {
            msg_send![screen, visibleFrame]
        };
        let origin = NSPoint::new(
            area.origin.x + (area.size.width - width) / 2.,
            area.origin.y + (area.size.height - HEIGHT) / 2.,
        );
        let frame = NSRect::new(origin, NSSize::new(width, HEIGHT));
        let _: () = msg_send![*notice.panel, setFrame: frame display: YES];
        let inside = NSRect::new(
            NSPoint::new(
                (width - label.size.width) / 2.,
                (HEIGHT - label.size.height) / 2.,
            ),
            label.size,
        );
        let _: () = msg_send![*notice.label, setFrame: inside];
    }
}

unsafe fn announce(text: &str) {
    unsafe {
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let priority: id = msg_send![class!(NSNumber), numberWithInteger: PRIORITY_HIGH];
        let keys = [string("AXAnnouncementKey"), string("AXPriorityKey")];
        let values = [string(text), priority];
        let info: id = msg_send![class!(NSDictionary), dictionaryWithObjects: values.as_ptr() forKeys: keys.as_ptr() count: 2usize];
        NSAccessibilityPostNotificationWithUserInfo(app, string("AXAnnouncementRequested"), info);
    }
}

/// An autoreleased `NSString`.
unsafe fn string(text: &str) -> id {
    unsafe {
        let made = NSString::alloc(nil).init_str(text);
        msg_send![made, autorelease]
    }
}
