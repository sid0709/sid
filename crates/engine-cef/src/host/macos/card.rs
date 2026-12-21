//! The soft shadow a card of Sid's casts on the page it stays over (the default-browser card).
//! The page's window is cut open where the card is, so what Sid draws beneath, the card's own
//! shadow among it, is covered by the page. This shadow is a layer of the page's own window: its
//! mask cuts the card's inside away and leaves the shadow round it, on the page.

use std::ffi::c_void;

use cocoa::{
    base::{id, nil},
    foundation::{NSPoint, NSRect, NSSize},
};
use objc::{class, msg_send, sel, sel_impl};

/// What the layer is called, to find it again.
const NAME: *const std::ffi::c_char = c"sidCardShadow".as_ptr();

/// How the shadow falls, as the canvas draws the card's: down by 8, blurred by 22 (the layer's
/// radius is half a CSS blur).
const DOWN: f64 = 8.;
const RADIUS: f64 = 11.;
const OPACITY: f32 = 0.16;
/// In front of whatever the page's own layers are.
const FRONT: f64 = 1000.;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPathCreateWithRoundedRect(
        rect: NSRect,
        corner_width: f64,
        corner_height: f64,
        transform: *const c_void,
    ) -> *mut c_void;
    fn CGPathRelease(path: *mut c_void);
}

/// The layer that `layer` has for the shadow, if it has one.
///
/// # Safety
/// `layer` is a live CALayer, used on the AppKit thread.
unsafe fn found(layer: id) -> id {
    // SAFETY: The layer and its sublayers are live; the name is a C string.
    unsafe {
        let wanted: id = msg_send![class!(NSString), stringWithUTF8String: NAME];
        let sublayers: id = msg_send![layer, sublayers];
        if sublayers.is_null() {
            return nil;
        }
        let count: usize = msg_send![sublayers, count];
        for index in 0..count {
            let sublayer: id = msg_send![sublayers, objectAtIndex: index];
            let name: id = msg_send![sublayer, name];
            let same: cocoa::base::BOOL = msg_send![wanted, isEqualToString: name];
            if same != cocoa::base::NO {
                return sublayer;
            }
        }
        nil
    }
}

/// Draws the shadow round `card` (in the layer's terms, from its bottom left, and how round) in
/// `layer`, or takes it away.
///
/// # Safety
/// `layer` is a live CALayer, used on the AppKit thread.
pub(super) unsafe fn shade(layer: id, card: Option<(NSRect, f64)>) {
    // SAFETY: The layer is live; what is made here is retained by the layer that takes it.
    unsafe {
        let mut shadow = found(layer);
        let Some((rect, radius)) = card else {
            if !shadow.is_null() {
                let _: () = msg_send![shadow, removeFromSuperlayer];
            }
            return;
        };
        // No animation: the shadow is where the card is, at once.
        let transaction = class!(CATransaction);
        let _: () = msg_send![transaction, begin];
        let _: () = msg_send![transaction, setDisableActions: cocoa::base::YES];
        if shadow.is_null() {
            shadow = msg_send![class!(CALayer), layer];
            let name: id = msg_send![class!(NSString), stringWithUTF8String: NAME];
            let _: () = msg_send![shadow, setName: name];
            let black: id = msg_send![class!(NSColor), blackColor];
            let black: *const c_void = msg_send![black, CGColor];
            let _: () = msg_send![shadow, setShadowColor: black];
            let _: () = msg_send![shadow, setShadowOpacity: OPACITY];
            let _: () = msg_send![shadow, setShadowRadius: RADIUS];
            let _: () = msg_send![shadow, setShadowOffset: NSSize::new(0., -DOWN)];
            let _: () = msg_send![shadow, setZPosition: FRONT];
            let _: () = msg_send![layer, addSublayer: shadow];
        }
        let bounds: NSRect = msg_send![layer, bounds];
        let _: () = msg_send![shadow, setFrame: NSRect::new(NSPoint::new(0., 0.), bounds.size)];
        let path = CGPathCreateWithRoundedRect(rect, radius, radius, std::ptr::null());
        if !path.is_null() {
            let _: () = msg_send![shadow, setShadowPath: path];
            CGPathRelease(path);
        }
        let _: () = msg_send![transaction, commit];
    }
}
