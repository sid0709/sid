use std::{ffi::c_void, ptr::null_mut, sync::OnceLock};

use cocoa::{
    base::{id, nil},
    foundation::{NSPoint, NSRect, NSSize, NSString},
};
use objc::{
    class,
    declare::ClassDecl,
    msg_send,
    runtime::{Class, Object, Sel},
    sel, sel_impl,
};

use crate::{OverlayRect, Viewport};

const CUTOUT: &str = "sidOverlayCutout";
const CARD: &str = "sidOverlayCard";

pub(super) fn view_class() -> &'static Class {
    static VIEW_CLASS: OnceLock<&'static Class> = OnceLock::new();
    VIEW_CLASS.get_or_init(|| {
        let mut class = ClassDecl::new("SidChromiumContainerView", class!(NSView))
            .expect("Sid's Chromium container class is registered once");
        class.add_ivar::<NSRect>(CUTOUT);
        class.add_ivar::<NSRect>(CARD);
        // SAFETY: The selector has AppKit's NSPoint argument and NSView return type.
        unsafe {
            class.add_method(
                sel!(hitTest:),
                hit_test as extern "C" fn(&Object, Sel, NSPoint) -> id,
            )
        };
        class.register()
    })
}

extern "C" fn hit_test(view: &Object, _: Sel, point: NSPoint) -> id {
    // SAFETY: AppKit invokes this on the UI thread for our registered subclass.
    unsafe {
        let parent: id = msg_send![view, superview];
        let local: NSPoint = msg_send![view, convertPoint: point fromView: parent];
        let inside = |hole: &NSRect| {
            local.x >= hole.origin.x
                && local.x < hole.origin.x + hole.size.width
                && local.y >= hole.origin.y
                && local.y < hole.origin.y + hole.size.height
        };
        if inside(view.get_ivar::<NSRect>(CUTOUT)) || inside(view.get_ivar::<NSRect>(CARD)) {
            return nil;
        }
        msg_send![super(view, class!(NSView)), hitTest: point]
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
    fn CGPathRelease(path: *mut c_void);
}

pub(super) fn apply(
    container: id,
    viewport: Viewport,
    overlay: Option<OverlayRect>,
    card: Option<OverlayRect>,
) {
    // A hole in the layer, from its bottom left.
    let hole_of = |rect: OverlayRect| {
        NSRect::new(
            NSPoint::new(
                f64::from(rect.x - viewport.x),
                f64::from(viewport.height - (rect.y - viewport.y) - rect.height),
            ),
            NSSize::new(f64::from(rect.width), f64::from(rect.height)),
        )
    };
    let none = NSRect::new(NSPoint::new(0., 0.), NSSize::new(0., 0.));
    let (hole, radius) = overlay.map_or((none, 0.), |rect| (hole_of(rect), f64::from(rect.radius)));
    let (card, card_radius) = card.map_or((none, 0.), |rect| (hole_of(rect), f64::from(rect.radius)));
    // Where something else is drawn over the card, the card's own hole goes: under the even-odd
    // rule, what the two share would show the page again.
    let card_open = card.size.width > 0. && !meet(card, hole);
    // SAFETY: The retained container owns its layer and is used on the AppKit thread. The
    // shape layer retains the path and the container layer retains the shape layer.
    unsafe {
        (*container).set_ivar(CUTOUT, hole);
        (*container).set_ivar(CARD, card);
        let layer: id = msg_send![container, layer];
        super::card::shade(layer, card_open.then_some((card, card_radius)));
        if hole.size.width == 0. && !card_open {
            let _: () = msg_send![layer, setMask: nil];
            return;
        }
        let path = CGPathCreateMutable();
        if path.is_null() {
            return;
        }
        let bounds: NSRect = msg_send![container, bounds];
        CGPathAddRect(path, null_mut(), bounds);
        if hole.size.width > 0. && hole.size.height > 0. {
            CGPathAddRoundedRect(path, null_mut(), hole, radius, radius);
        }
        if card_open {
            CGPathAddRoundedRect(path, null_mut(), card, card_radius, card_radius);
        }
        let mask: id = msg_send![class!(CAShapeLayer), layer];
        let rule = NSString::alloc(nil).init_str("even-odd");
        let _: () = msg_send![mask, setFrame: bounds];
        let _: () = msg_send![mask, setFillRule: rule];
        let _: () = msg_send![mask, setPath: path];
        let _: () = msg_send![layer, setMask: mask];
        let _: () = msg_send![rule, release];
        CGPathRelease(path);
    }
}

/// Whether two rectangles share any ground.
pub(super) fn meet(a: NSRect, b: NSRect) -> bool {
    a.size.width > 0.
        && b.size.width > 0.
        && a.origin.x < b.origin.x + b.size.width
        && b.origin.x < a.origin.x + a.size.width
        && a.origin.y < b.origin.y + b.size.height
        && b.origin.y < a.origin.y + a.size.height
}
