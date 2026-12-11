//! The rectangles of a page's window.

use cocoa::foundation::{NSPoint, NSRect, NSSize};

use crate::{OverlayRect, Viewport};

/// The rectangle with its edges on whole points, so that the page is not blurred by half a
/// point.
pub(super) fn on_whole_points(rect: NSRect) -> NSRect {
    let x = rect.origin.x.round();
    let y = rect.origin.y.round();
    NSRect::new(
        NSPoint::new(x, y),
        NSSize::new(
            (rect.origin.x + rect.size.width).round() - x,
            (rect.origin.y + rect.size.height).round() - y,
        ),
    )
}

pub(super) fn as_tuple(rect: NSRect) -> (f64, f64, f64, f64) {
    (
        rect.origin.x,
        rect.origin.y,
        rect.size.width,
        rect.size.height,
    )
}

pub(super) fn same_rect(left: NSRect, right: NSRect) -> bool {
    as_tuple(left) == as_tuple(right)
}

/// Where the overlay is inside the page's window, which AppKit draws from the bottom left, as
/// the layer of the window's content sees it.
pub(super) fn hole_in(viewport: Viewport, overlay: OverlayRect) -> NSRect {
    NSRect::new(
        NSPoint::new(
            f64::from(overlay.x - viewport.x),
            f64::from(viewport.height - (overlay.y - viewport.y) - overlay.height),
        ),
        NSSize::new(f64::from(overlay.width), f64::from(overlay.height)),
    )
}

/// A page parked outside Sid's window: a background page that loads without being seen.
pub(crate) fn is_parked(viewport: Viewport) -> bool {
    viewport.x + viewport.width <= 0
}

/// Whether the page's window lets the mouse go by to Sid's window below: when the page is parked
/// off the screen, and while something of Sid's is drawn over the page (a menu, a form, a card).
/// A Views window takes every click in its frame, in the transparent hole too, so the hole alone
/// would show Sid's form over the page and give its clicks to the page.
pub(super) fn ignores_mouse(parked: bool, cut: bool) -> bool {
    parked || cut
}
