//! Brings back a window of Sid's that macOS took out of every Space. Such a window is drawn on no screen, though
//! AppKit counts it shown and Sid runs: twice (2026-12-20, 2026-12-21) the window server took Sid's browser window
//! and its pages' windows out of their Space as a page's native menu appeared, and they stayed out of sight for
//! minutes (docs/diagnostics.md). The log of the windows finds such a window (`diagnostics/macos/windows.rs`) and asks
//! for it here, and so does a click on Sid in the Dock.
//!
//! What the window server answers to, from its own log of 2026-12-21: ordering the lost window out and in, and putting
//! it in every Space, left it in none (Sid 2.5.2's two ways), while each page window taken off it joined the Space in
//! front at once. So the first way makes the lost window itself such a child for a moment, of a helper window in that
//! Space; the second is AppKit's own way to bring a window to the Space in front, as it is made key while Sid is in
//! front.

use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use cocoa::{
    base::{BOOL, NO, YES, id, nil},
    foundation::{NSPoint, NSRect, NSSize},
};
use objc::{class, msg_send, sel, sel_impl};

/// `NSWindowAbove`.
const ABOVE: isize = 1;
/// `NSWindowCollectionBehaviorCanJoinAllSpaces`.
const IN_EVERY_SPACE: usize = 1;
/// `NSWindowCollectionBehaviorMoveToActiveSpace`.
const TO_ACTIVE_SPACE: usize = 1 << 1;
/// `NSBackingStoreBuffered`.
const BUFFERED: usize = 2;
/// How long a window keeps the behavior of the second way, and the keyboard, before both go back.
const SETTLE: Duration = Duration::from_millis(500);

/// A window that was made key to bring it to the Space in front: the behavior it had, the window that had the keyboard
/// before, and when.
struct Moved {
    number: isize,
    behavior: usize,
    key_before: isize,
    at: Instant,
}

thread_local! {
    /// The windows of the second way, until `settle` gives back what they had.
    static MOVED: RefCell<Vec<Moved>> = const { RefCell::new(Vec::new()) };
}

/// How a window is brought back.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Way {
    /// A child of a helper window in the Space in front for a moment, then taken off it again.
    Group,
    /// Made key with AppKit's move to the active Space, while Sid is in front.
    Activate,
}

impl Way {
    /// The way of the `count`th try, from 1.
    pub(crate) fn of_try(count: u32) -> Self {
        if count <= 1 {
            Self::Group
        } else {
            Self::Activate
        }
    }

    /// Whether the way needs Sid in front: the second waits for it.
    pub(crate) fn needs_front(self) -> bool {
        self == Self::Activate
    }

    pub(crate) fn says(self) -> &'static str {
        match self {
            Self::Group => "making it a child of a window in the Space in front for a moment",
            Self::Activate => "making it key with the move to the active Space",
        }
    }
}

/// Whether Sid is the app in front. On the main thread.
pub(crate) fn in_front() -> bool {
    // SAFETY: A property of the application, on the main thread.
    unsafe {
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let active: BOOL = msg_send![app, isActive];
        active == YES
    }
}

/// Brings back window `number`, `way`, with its child windows (the pages' windows over it) taken off it first and put
/// back over it after. False when Sid has no such window. On the main thread.
pub(crate) fn bring_back(number: isize, way: Way) -> bool {
    // SAFETY: AppKit's windows of the app's, used on the main thread. The child windows are retained while they are
    // off their parent and released once they are back; the helper is closed and released here.
    unsafe {
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let window: id = msg_send![app, windowWithWindowNumber: number];
        if window.is_null() {
            return false;
        }
        let key: id = msg_send![app, keyWindow];
        let children = take_children(window);
        match way {
            Way::Group => {
                let frame: NSRect = msg_send![window, frame];
                let helper = helper_at(frame);
                let _: () = msg_send![helper, addChildWindow: window ordered: ABOVE];
                let _: () = msg_send![helper, removeChildWindow: window];
                let _: () = msg_send![helper, orderOut: nil];
                let _: () = msg_send![helper, close];
                let _: () = msg_send![helper, release];
                let _: () = msg_send![window, orderFront: nil];
            }
            Way::Activate => {
                let behavior: usize = msg_send![window, collectionBehavior];
                let moving = (behavior & !IN_EVERY_SPACE) | TO_ACTIVE_SPACE;
                let _: () = msg_send![window, setCollectionBehavior: moving];
                let key_before: isize = if key.is_null() || key == window {
                    0
                } else {
                    msg_send![key, windowNumber]
                };
                let _: () = msg_send![window, makeKeyAndOrderFront: nil];
                MOVED.with_borrow_mut(|moved| {
                    moved.push(Moved {
                        number,
                        behavior,
                        key_before,
                        at: Instant::now(),
                    });
                });
            }
        }
        put_back(window, &children);
        if way == Way::Group && !key.is_null() && (key == window || children.contains(&key)) {
            let _: () = msg_send![key, makeKeyWindow];
        }
        for child in children {
            let _: () = msg_send![child, release];
        }
        true
    }
}

/// Gives the windows of the second way, a moment on, the behavior they had, and the keyboard back to the window that
/// had it. On the main thread, at each look at the windows.
pub(crate) fn settle() {
    let now = Instant::now();
    let due: Vec<Moved> = MOVED.with_borrow_mut(|moved| {
        let (due, kept): (Vec<_>, Vec<_>) = moved
            .drain(..)
            .partition(|one| now.duration_since(one.at) >= SETTLE);
        *moved = kept;
        due
    });
    for one in due {
        // SAFETY: AppKit's windows of the app's, if they are still there, on the main thread.
        unsafe {
            let app: id = msg_send![class!(NSApplication), sharedApplication];
            let window: id = msg_send![app, windowWithWindowNumber: one.number];
            if !window.is_null() {
                let _: () = msg_send![window, setCollectionBehavior: one.behavior];
            }
            let before: id = if one.key_before == 0 {
                nil
            } else {
                msg_send![app, windowWithWindowNumber: one.key_before]
            };
            let shown: BOOL = if before.is_null() {
                NO
            } else {
                msg_send![before, isVisible]
            };
            if shown == YES {
                let _: () = msg_send![before, makeKeyWindow];
            }
        }
    }
}

/// A window no one sees or clicks, at the top left of `frame` (in screen points), in the Space in front of that screen:
/// a window ordered in for the first time joins it. Retained; the caller closes and releases it.
///
/// SAFETY: On the main thread.
unsafe fn helper_at(frame: NSRect) -> id {
    let at = NSRect::new(
        NSPoint::new(
            frame.origin.x + 1.0,
            frame.origin.y + frame.size.height - 2.0,
        ),
        NSSize::new(1.0, 1.0),
    );
    // SAFETY: as the caller says; a borderless window made and set up before it is ordered in.
    unsafe {
        let helper: id = msg_send![class!(NSWindow), alloc];
        let helper: id = msg_send![helper, initWithContentRect: at styleMask: 0usize backing: BUFFERED defer: NO];
        let _: () = msg_send![helper, setReleasedWhenClosed: NO];
        let _: () = msg_send![helper, setAlphaValue: 0.0f64];
        let _: () = msg_send![helper, setIgnoresMouseEvents: YES];
        let _: () = msg_send![helper, setHasShadow: NO];
        let _: () = msg_send![helper, orderFrontRegardless];
        helper
    }
}

/// Takes every child window off `window`, retained, in the order they were put on.
///
/// SAFETY: `window` is a live window of the app's, on the main thread.
unsafe fn take_children(window: id) -> Vec<id> {
    // SAFETY: as the caller says; each child is retained before it comes off its parent, which held it until then.
    unsafe {
        let list: id = msg_send![window, childWindows];
        let count: usize = if list.is_null() {
            0
        } else {
            msg_send![list, count]
        };
        let children: Vec<id> = (0..count)
            .map(|index| {
                let child: id = msg_send![list, objectAtIndex: index];
                let _: id = msg_send![child, retain];
                child
            })
            .collect();
        for child in &children {
            let _: () = msg_send![window, removeChildWindow: *child];
        }
        children
    }
}

/// Puts the child windows back over `window`, in their order, each ordered in over it as `ChromeWindow::place` puts a
/// page's window.
///
/// SAFETY: `window` and `children` are live windows of the app's, on the main thread.
unsafe fn put_back(window: id, children: &[id]) {
    // SAFETY: as the caller says.
    unsafe {
        let number: isize = msg_send![window, windowNumber];
        for child in children {
            let _: () = msg_send![window, addChildWindow: *child ordered: ABOVE];
            let _: () = msg_send![*child, orderWindow: ABOVE relativeTo: number];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Way;

    #[test]
    fn the_second_try_waits_for_sid_in_front_and_makes_the_window_key() {
        assert_eq!(Way::of_try(0), Way::Group);
        assert_eq!(Way::of_try(1), Way::Group);
        assert_eq!(Way::of_try(2), Way::Activate);
        assert!(!Way::Group.needs_front());
        assert!(Way::Activate.needs_front());
        assert!(Way::Activate.says().contains("active Space"));
    }
}
