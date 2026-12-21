//! The shape a page's window is cut to. What the window shows is the whole of it, less the rounded
//! hole of something of Sid's drawn over the page (a menu, a form) and less the corner a split
//! view's chip stands in (`Local`); the window below shows through the rest. The shape is a
//! `CAShapeLayer` mask on the window's content layer, filled by the even-odd rule: each part that is
//! taken out is a path inside the whole.

use std::{ffi::c_void, ptr::null};

use cocoa::{
    base::{id, nil},
    foundation::{NSPoint, NSRect, NSSize},
};
use objc::{class, msg_send, sel, sel_impl};

use crate::{Notch, Viewport};

/// How far the cut goes past the window's right and bottom edges, so that no edge of it is left
/// inside.
const BEYOND: f64 = 4.;

/// A page's notch as its own window sees it: how far in from the window's left edge, and down from
/// its top, the cut starts (it goes on to the bottom right), and how round the page is where it
/// meets the cut: at the cut's top left (`radius`) and at its two ends (`ear`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Local {
    pub left: f64,
    pub top: f64,
    pub radius: f64,
    pub ear: f64,
}

impl Local {
    pub(super) fn of(viewport: Viewport, notch: Notch) -> Self {
        Self {
            left: f64::from(notch.x - viewport.x),
            top: f64::from(notch.y - viewport.y),
            radius: f64::from(notch.radius.max(0)),
            ear: f64::from(notch.ear.max(0)),
        }
    }
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPathCreateMutable() -> *mut c_void;
    fn CGPathAddRect(path: *mut c_void, transform: *const c_void, rect: NSRect);
    fn CGPathAddRoundedRect(
        path: *mut c_void,
        transform: *const c_void,
        rect: NSRect,
        corner_width: f64,
        corner_height: f64,
    );
    fn CGPathMoveToPoint(path: *mut c_void, transform: *const c_void, x: f64, y: f64);
    fn CGPathAddLineToPoint(path: *mut c_void, transform: *const c_void, x: f64, y: f64);
    fn CGPathAddArcToPoint(
        path: *mut c_void,
        transform: *const c_void,
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        radius: f64,
    );
    fn CGPathCloseSubpath(path: *mut c_void);
    fn CGPathRelease(path: *mut c_void);
    #[cfg(test)]
    fn CGPathContainsPoint(
        path: *const c_void,
        transform: *const c_void,
        point: NSPoint,
        even_odd: bool,
    ) -> bool;
}

/// The cut, in the window's layer (from its bottom left, as AppKit draws): everything right of
/// `local.left` and under `local.top`. None when none of the window is in it.
fn cut(bounds: NSRect, local: Local) -> Option<NSRect> {
    let (left, top_edge) = (local.left, bounds.size.height - local.top);
    if left >= bounds.size.width || top_edge <= 0. {
        return None;
    }
    Some(NSRect::new(
        NSPoint::new(left, -BEYOND),
        NSSize::new(bounds.size.width + BEYOND - left, top_edge + BEYOND),
    ))
}

/// What two rectangles have in common, if they overlap.
fn overlap(a: NSRect, b: NSRect) -> Option<NSRect> {
    let left = a.origin.x.max(b.origin.x);
    let bottom = a.origin.y.max(b.origin.y);
    let right = (a.origin.x + a.size.width).min(b.origin.x + b.size.width);
    let top = (a.origin.y + a.size.height).min(b.origin.y + b.size.height);
    (right > left && top > bottom).then(|| {
        NSRect::new(
            NSPoint::new(left, bottom),
            NSSize::new(right - left, top - bottom),
        )
    })
}

/// Adds the cut as a path, in the layer's terms (from its bottom left). It is the corner from `left`
/// and `top` on, with the page's concave corner round at its top left (`radius`) and two ears: the
/// page's right and bottom edges are met in a curve (`ear`) and not at a square corner. The path goes
/// on past the window's edges, so that no edge of it is left inside.
///
/// # Safety
/// `path` is a live mutable CGPath.
unsafe fn add_cut(path: *mut c_void, bounds: NSRect, local: Local) {
    let (width, height) = (bounds.size.width, bounds.size.height);
    // A distance down from the window's top is a height in the layer.
    let up = |down: f64| height - down;
    let (left, top) = (local.left, local.top);
    let round = local.radius.min(width - left).min(height - top).max(0.);
    let ear = local.ear.min(width - left).min(height - top).max(0.);
    // SAFETY: The caller gives a live path.
    unsafe {
        // Along the cut's top edge to the page's right edge, which it meets in a curve.
        CGPathMoveToPoint(path, null(), left + round, up(top));
        CGPathAddLineToPoint(path, null(), width - ear, up(top));
        CGPathAddArcToPoint(path, null(), width, up(top), width, up(top - ear), ear);
        // Out past the window and round to its bottom edge, which it meets in a curve.
        CGPathAddLineToPoint(path, null(), width + BEYOND, up(top - ear));
        CGPathAddLineToPoint(path, null(), width + BEYOND, -BEYOND);
        CGPathAddLineToPoint(path, null(), left - ear, -BEYOND);
        CGPathAddLineToPoint(path, null(), left - ear, 0.);
        CGPathAddArcToPoint(path, null(), left, 0., left, ear, ear);
        // Up the cut's left edge and round its top left corner.
        CGPathAddLineToPoint(path, null(), left, up(top + round));
        CGPathAddArcToPoint(path, null(), left, up(top), left + round, up(top), round);
        CGPathCloseSubpath(path);
    }
}

/// The path of the window `bounds` with the parts taken out: a rounded `hole`, a `card` that stays
/// over the page, and the corner `notch` cuts. The caller releases it. Null when none could be
/// made. Where `hole` is drawn over the card, the card's own part goes: under the even-odd rule
/// what the two share would show the page again.
///
/// # Safety
/// Calls CoreGraphics; the result is a CGPath the caller owns.
pub(super) unsafe fn build(
    bounds: NSRect,
    hole: Option<(NSRect, f64)>,
    notch: Option<Local>,
    card: Option<(NSRect, f64)>,
) -> *mut c_void {
    // SAFETY: Plain CoreGraphics calls on the path made here.
    unsafe {
        let path = CGPathCreateMutable();
        if path.is_null() {
            return path;
        }
        CGPathAddRect(path, null(), bounds);
        let cutaway = notch.and_then(|local| cut(bounds, local));
        if let Some(local) = notch.filter(|_| cutaway.is_some()) {
            add_cut(path, bounds, local);
        }
        if let Some((rect, radius)) = hole {
            CGPathAddRoundedRect(path, null(), rect, radius, radius);
        }
        let card = open_card(hole, card);
        if let Some((rect, radius)) = card {
            CGPathAddRoundedRect(path, null(), rect, radius, radius);
        }
        // Where the notch and another part overlap the even-odd rule would show the page again:
        // what they share is taken out once more. (The part's round corners are not followed there.)
        for (opening, _) in [hole, card].into_iter().flatten() {
            if let Some(both) = cutaway.and_then(|cutaway| overlap(cutaway, opening)) {
                CGPathAddRect(path, null(), both);
            }
        }
        path
    }
}

/// The card as it is cut: none where `hole` is drawn over it.
pub(super) fn open_card(
    hole: Option<(NSRect, f64)>,
    card: Option<(NSRect, f64)>,
) -> Option<(NSRect, f64)> {
    card.filter(|(rect, _)| hole.is_none_or(|(hole, _)| overlap(*rect, hole).is_none()))
}

/// Shows the whole of the layer again.
///
/// # Safety
/// `layer` is a live CALayer, used on the AppKit thread.
pub(super) unsafe fn clear(layer: id) {
    // SAFETY: The layer is live.
    unsafe {
        let _: () = msg_send![layer, setMask: nil];
    }
}

/// Cuts the layer to the shape: the whole of `bounds` less `hole`, `card` and the corner `notch`
/// cuts.
///
/// # Safety
/// `layer` is a live CALayer, used on the AppKit thread.
pub(super) unsafe fn apply(
    layer: id,
    bounds: NSRect,
    hole: Option<(NSRect, f64)>,
    notch: Option<Local>,
    card: Option<(NSRect, f64)>,
) {
    // SAFETY: The layer is live and the path is released after the shape layer retains it; the
    // content layer retains the shape layer.
    unsafe {
        let path = build(bounds, hole, notch, card);
        if path.is_null() {
            return;
        }
        let mask: id = msg_send![class!(CAShapeLayer), layer];
        let rule: id = msg_send![class!(NSString), stringWithUTF8String: c"even-odd".as_ptr()];
        let _: () = msg_send![mask, setFrame: bounds];
        let _: () = msg_send![mask, setFillRule: rule];
        let _: () = msg_send![mask, setPath: path];
        let _: () = msg_send![layer, setMask: mask];
        CGPathRelease(path);
    }
}

/// Whether the window shows the point, by the shape: for the tests.
#[cfg(test)]
pub(super) fn shows(
    bounds: NSRect,
    hole: Option<(NSRect, f64)>,
    notch: Option<Local>,
    card: Option<(NSRect, f64)>,
    point: NSPoint,
) -> bool {
    // SAFETY: The path is made, asked and released here.
    unsafe {
        let path = build(bounds, hole, notch, card);
        assert!(!path.is_null());
        let shown = CGPathContainsPoint(path, null(), point, true);
        CGPathRelease(path);
        shown
    }
}
