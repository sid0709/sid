//! The mouse in a page's notch. A page's window takes every click in its frame, in the part a notch
//! cut away too (`mask.rs`), so a press on what Sid draws in the notch (the chip of a split view's
//! pane, in Sid's window below) would go to the page. While the pointer is over the notch the page's
//! window lets the mouse go by, as it does for a form of Sid's over the page (`ignores_mouse`), and it
//! takes the mouse again when the pointer is out. The pointer is looked at each time the engine
//! runs (at least 30 times a second, `pump_schedule.rs`), and never while a button is held: a press
//! that began in the page goes on in it, and one that began in the notch stays Sid's.

use std::cell::RefCell;

use cocoa::{
    base::{BOOL, NO, YES, id},
    foundation::{NSPoint, NSRect, NSSize},
};
use objc::{class, msg_send, sel, sel_impl};

/// A page window that has a notch.
struct Hot {
    /// The page's window, kept while it is here.
    window: id,
    /// Where the notch starts: in from the window's left edge and down from its top.
    left: f64,
    top: f64,
    /// Whether the window ignores the mouse whatever the pointer does: its page is parked, or
    /// something of Sid's is drawn over it.
    base: bool,
    inside: bool,
}

thread_local! {
    static HOT: RefCell<Vec<Hot>> = const { RefCell::new(Vec::new()) };
}

/// Tells that `window` has a notch from `corner` (how far in and down it starts) or has none, and
/// whether it ignores the mouse anyway (`base`). Answers whether it ignores the mouse now.
pub(super) fn arm(window: id, corner: Option<(f64, f64)>, base: bool) -> bool {
    if window.is_null() {
        return base;
    }
    HOT.with_borrow_mut(|hot| {
        let at = hot.iter().position(|entry| entry.window == window);
        match (corner, at) {
            (Some((left, top)), Some(at)) => {
                let entry = &mut hot[at];
                entry.left = left;
                entry.top = top;
                entry.base = base;
                base || entry.inside
            }
            (Some((left, top)), None) => {
                // SAFETY: The window is live; it is kept until `arm` lets it go.
                let _: id = unsafe { msg_send![window, retain] };
                hot.push(Hot {
                    window,
                    left,
                    top,
                    base,
                    inside: false,
                });
                base
            }
            (None, Some(at)) => {
                let gone = hot.swap_remove(at);
                // SAFETY: Balances the retain made when the window came in.
                let _: () = unsafe { msg_send![gone.window, release] };
                base
            }
            (None, None) => base,
        }
    })
}

/// Where the notch is on the screen, from the window's frame there: from `left` in to the right
/// edge, and from `top` down to the bottom edge.
fn area(frame: NSRect, left: f64, top: f64) -> NSRect {
    NSRect::new(
        NSPoint::new(frame.origin.x + left, frame.origin.y),
        NSSize::new(
            (frame.size.width - left).max(0.),
            (frame.size.height - top).max(0.),
        ),
    )
}

fn holds(area: NSRect, point: NSPoint) -> bool {
    point.x >= area.origin.x
        && point.x < area.origin.x + area.size.width
        && point.y >= area.origin.y
        && point.y < area.origin.y + area.size.height
}

/// Looks at where the pointer is: each page window with a notch lets the mouse go by while the
/// pointer is over its notch.
pub(crate) fn poll() {
    HOT.with_borrow_mut(|hot| {
        if hot.is_empty() {
            return;
        }
        // SAFETY: Class methods of AppKit, used on its thread.
        let held: usize = unsafe { msg_send![class!(NSEvent), pressedMouseButtons] };
        if held != 0 {
            return;
        }
        // SAFETY: As above.
        let pointer: NSPoint = unsafe { msg_send![class!(NSEvent), mouseLocation] };
        for entry in hot.iter_mut() {
            // SAFETY: The window is kept live while it is in the list.
            let (frame, shown): (NSRect, BOOL) = unsafe {
                (
                    msg_send![entry.window, frame],
                    msg_send![entry.window, isVisible],
                )
            };
            let inside = shown == YES && holds(area(frame, entry.left, entry.top), pointer);
            if inside != entry.inside {
                entry.inside = inside;
                // SAFETY: The window is live.
                let _: () = unsafe {
                    msg_send![
                        entry.window,
                        setIgnoresMouseEvents: if entry.base || inside { YES } else { NO }
                    ]
                };
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
        NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
    }

    #[test]
    fn the_notch_is_the_bottom_right_of_the_window_on_the_screen() {
        // A window 800 wide and 600 tall, its bottom left at (100, 50) on the screen; the notch
        // starts 700 in and 560 down, so it is 100 wide and 40 tall at the window's bottom right.
        let notch = area(rect(100., 50., 800., 600.), 700., 560.);
        assert_eq!(
            (
                notch.origin.x,
                notch.origin.y,
                notch.size.width,
                notch.size.height
            ),
            (800., 50., 100., 40.)
        );
        assert!(holds(notch, NSPoint::new(850., 70.)));
        assert!(holds(notch, NSPoint::new(800., 50.)));
        // Above it, left of it, and past its edges.
        assert!(!holds(notch, NSPoint::new(850., 100.)));
        assert!(!holds(notch, NSPoint::new(799., 70.)));
        assert!(!holds(notch, NSPoint::new(900., 70.)));
        assert!(!holds(notch, NSPoint::new(850., 49.)));
    }

    #[test]
    fn a_notch_that_starts_outside_the_window_holds_nothing() {
        let notch = area(rect(0., 0., 800., 600.), 900., 700.);
        assert_eq!((notch.size.width, notch.size.height), (0., 0.));
        assert!(!holds(notch, NSPoint::new(10., 10.)));
    }

    #[test]
    fn a_window_that_is_not_there_is_left_as_it_was() {
        // No window to arm: the answer is only whether it ignores the mouse anyway.
        assert!(!arm(std::ptr::null_mut(), Some((1., 1.)), false));
        assert!(arm(std::ptr::null_mut(), None, true));
    }
}
