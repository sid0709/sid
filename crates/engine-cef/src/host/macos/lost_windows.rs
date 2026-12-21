//! Brings back a window of Sid's that macOS took out of every Space. Such a window is drawn on no
//! screen, though AppKit counts it shown and Sid runs: on 2026-12-20 the window server took Sid's
//! browser window and its page's window out of their Space as a page's native menu opened, and
//! they stayed out of sight for minutes, a click on Sid in the Dock doing nothing
//! (docs/diagnostics.md). The log of the windows finds such a window
//! (`diagnostics/macos/windows.rs`) and asks for it here, and so does a click on Sid in the Dock.

use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use cocoa::base::{BOOL, YES, id, nil};
use objc::{class, msg_send, sel, sel_impl};

/// `NSWindowAbove`.
const ABOVE: isize = 1;
/// `NSWindowCollectionBehaviorCanJoinAllSpaces`.
const IN_EVERY_SPACE: usize = 1;
/// How long a window stays in every Space before it is in the one in front alone.
const SETTLE: Duration = Duration::from_millis(500);

thread_local! {
    /// The windows put in every Space (`Way::EverySpace`), with the behavior they had before and
    /// when; `settle` gives it back.
    static IN_EVERY: RefCell<Vec<(isize, usize, Instant)>> = const { RefCell::new(Vec::new()) };
}

/// How a window is brought back.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Way {
    /// Ordered out and in again: AppKit puts a window it orders in into the Space in front.
    Reorder,
    /// In every Space for a moment, then in the one in front alone (`settle`): for a window that
    /// was ordered out and in again and is still in no Space.
    EverySpace,
}

impl Way {
    /// The way of the `count`th try, from 1.
    pub(crate) fn of_try(count: u32) -> Self {
        if count <= 1 {
            Self::Reorder
        } else {
            Self::EverySpace
        }
    }

    pub(crate) fn says(self) -> &'static str {
        match self {
            Self::Reorder => "ordering it out and in again",
            Self::EverySpace => "putting it in every Space for a moment",
        }
    }
}

/// Brings back window `number`, `way`: its child windows (the pages' windows over it) come off it
/// first and go back over it after, and the window that had the keyboard has it again. False when
/// Sid has no such window. On the main thread.
pub(crate) fn bring_back(number: isize, way: Way) -> bool {
    // SAFETY: AppKit's windows of the app's, used on the main thread. The child windows are
    // retained while they are off their parent and released once they are back.
    unsafe {
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let window: id = msg_send![app, windowWithWindowNumber: number];
        if window.is_null() {
            return false;
        }
        let key: id = msg_send![app, keyWindow];
        let active: BOOL = msg_send![app, isActive];
        let children = take_children(window);
        match way {
            Way::Reorder => {
                let _: () = msg_send![window, orderOut: nil];
            }
            Way::EverySpace => {
                let behavior: usize = msg_send![window, collectionBehavior];
                let _: () = msg_send![window, setCollectionBehavior: behavior | IN_EVERY_SPACE];
                IN_EVERY.with_borrow_mut(|list| list.push((number, behavior, Instant::now())));
            }
        }
        if key == window && active == YES {
            let _: () = msg_send![window, makeKeyAndOrderFront: nil];
        } else {
            let _: () = msg_send![window, orderFront: nil];
        }
        put_back(window, &children);
        if !key.is_null() && key != window && children.contains(&key) {
            let _: () = msg_send![key, makeKeyWindow];
        }
        for child in children {
            let _: () = msg_send![child, release];
        }
        true
    }
}

/// Gives the windows put in every Space a moment ago the behavior they had: each stays in the
/// Space it is in front in. On the main thread, at each look at the windows.
pub(crate) fn settle() {
    let now = Instant::now();
    let due: Vec<(isize, usize)> = IN_EVERY.with_borrow_mut(|list| {
        let (due, kept): (Vec<_>, Vec<_>) = list
            .drain(..)
            .partition(|(_, _, at)| now.duration_since(*at) >= SETTLE);
        *list = kept;
        due.into_iter()
            .map(|(number, behavior, _)| (number, behavior))
            .collect()
    });
    for (number, behavior) in due {
        // SAFETY: AppKit's window of the app's, if it is still there, on the main thread.
        unsafe {
            let app: id = msg_send![class!(NSApplication), sharedApplication];
            let window: id = msg_send![app, windowWithWindowNumber: number];
            if !window.is_null() {
                let _: () = msg_send![window, setCollectionBehavior: behavior];
            }
        }
    }
}

/// Takes every child window off `window`, retained, in the order they were put on.
///
/// SAFETY: `window` is a live window of the app's, on the main thread.
unsafe fn take_children(window: id) -> Vec<id> {
    // SAFETY: as the caller says; each child is retained before it comes off its parent, which
    // held it until then.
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

/// Puts the child windows back over `window`, in their order, each ordered in over it as
/// `ChromeWindow::place` puts a page's window.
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
    fn the_second_try_puts_the_window_in_every_space() {
        assert_eq!(Way::of_try(0), Way::Reorder);
        assert_eq!(Way::of_try(1), Way::Reorder);
        assert_eq!(Way::of_try(2), Way::EverySpace);
        assert_eq!(Way::of_try(3), Way::EverySpace);
        assert!(Way::Reorder.says().contains("out and in"));
    }
}
