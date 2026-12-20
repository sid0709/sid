//! The drag of Sid's own app bundle from the guide's card, which System Settings' list takes as it takes an app
//! dragged from Finder: the pointer carries Sid's icon, the panel turns see-through to the pointer until the drag
//! ends, and how it ended is kept for the guide to read.
#![allow(unexpected_cfgs)]

use std::{cell::Cell, path::Path, ptr::null_mut, sync::OnceLock};

use cocoa::{
    appkit::NSEventType::{NSLeftMouseDragged, NSLeftMouseUp},
    base::{BOOL, NO, YES, id, nil},
    foundation::{NSPoint, NSRect, NSSize},
};
use gpui::Window;
use objc::{
    class,
    declare::ClassDecl,
    msg_send,
    runtime::{Class, Object, Protocol, Sel},
    sel, sel_impl,
};

use super::macos::{ns_string, ns_view};

/// The panel's opacity while Sid's icon is carried over it.
const SEE_THROUGH: f64 = 0.55;
/// What the drag puts on the pasteboard, as a drag of the app from Finder does.
const FILE_URL: &str = "public.file-url";
const URL: &str = "public.url";
const PROMISED_FILE_URL: &str = "com.apple.pasteboard.promised-file-url";
const PLAIN_TEXT: &str = "public.utf8-plain-text";

thread_local! {
    /// The guide's panel while a drag from it is under way, made solid again when the drag ends.
    static DRAGGED_FROM: Cell<id> = const { Cell::new(null_mut()) };
    /// How the last drag ended, until the guide reads it: whether System Settings took Sid.
    static OUTCOME: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Starts carrying Sid's app bundle from the guide's panel, Sid's icon under the pointer. The panel turns see-through
/// to the pointer until the drag ends, so the list under it can take the drop. False when the drag cannot start.
pub(super) fn begin_drag(window: &Window, bundle: &Path) -> bool {
    let (Some(view), Some(path)) = (ns_view(window), bundle.to_str()) else {
        return false;
    };
    // SAFETY: the window's live view on the main thread, inside the handling of the pointer's move with the button
    // down. AppKit retains the item, the writer and the icon for the drag.
    unsafe {
        let ns_window: id = msg_send![view, window];
        let event = drag_event(ns_window);
        if ns_window.is_null() || event.is_null() {
            return false;
        }
        let workspace: id = msg_send![class!(NSWorkspace), sharedWorkspace];
        let icon: id = msg_send![workspace, iconForFile: ns_string(path)];
        let _: () = msg_send![icon, setSize: NSSize::new(56., 56.)];
        let writer: id = msg_send![writer_class(), new];
        let item: id = msg_send![class!(NSDraggingItem), alloc];
        let item: id = msg_send![item, initWithPasteboardWriter: writer];
        let _: () = msg_send![writer, release];
        if item.is_null() {
            return false;
        }
        let point: NSPoint = msg_send![event, locationInWindow];
        let point: NSPoint = msg_send![view, convertPoint: point fromView: nil];
        let frame = NSRect::new(
            NSPoint::new(point.x - 28., point.y - 28.),
            NSSize::new(56., 56.),
        );
        let _: () = msg_send![item, setDraggingFrame: frame contents: icon];
        let items: id = msg_send![class!(NSArray), arrayWithObject: item];
        let _: () = msg_send![item, release];
        let session: id =
            msg_send![view, beginDraggingSessionWithItems: items event: event source: source()];
        if session.is_null() {
            return false;
        }
        let _: () = msg_send![session, setAnimatesToStartingPositionsOnCancelOrFail: YES];
        let _: () = msg_send![ns_window, setIgnoresMouseEvents: YES];
        let _: () = msg_send![ns_window, setAlphaValue: SEE_THROUGH];
        DRAGGED_FROM.with(|dragged| dragged.set(ns_window));
        OUTCOME.with(|outcome| outcome.set(None));
        true
    }
}

/// Whether Sid's icon is being carried from the panel now.
pub(super) fn dragging() -> bool {
    DRAGGED_FROM.with(|dragged| !dragged.get().is_null())
}

/// How the last drag ended, once: whether System Settings took Sid.
pub(super) fn take_outcome() -> Option<bool> {
    OUTCOME.with(Cell::take)
}

/// The panel is closing: a drag that ends later must not touch it.
pub(super) fn forget_panel() {
    DRAGGED_FROM.with(|dragged| dragged.set(null_mut()));
    OUTCOME.with(|outcome| outcome.set(None));
}

/// The pointer's move with the button down that starts the drag: AppKit's current event when it is that, else one
/// made at the pointer, as AppKit wants a dragged event to begin from.
unsafe fn drag_event(window: id) -> id {
    // SAFETY: the app and `window` are live on the main thread.
    unsafe {
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let current: id = msg_send![app, currentEvent];
        if current != nil {
            let kind: usize = msg_send![current, type];
            let from: id = msg_send![current, window];
            if kind == NSLeftMouseDragged as usize && from == window {
                return current;
            }
        }
        let point: NSPoint = msg_send![window, mouseLocationOutsideOfEventStream];
        let number: isize = msg_send![window, windowNumber];
        let flags: usize = msg_send![class!(NSEvent), modifierFlags];
        let process: id = msg_send![class!(NSProcessInfo), processInfo];
        let timestamp: f64 = msg_send![process, systemUptime];
        msg_send![class!(NSEvent), mouseEventWithType: NSLeftMouseDragged as usize
            location: point modifierFlags: flags timestamp: timestamp windowNumber: number
            context: nil eventNumber: 0isize clickCount: 1isize pressure: 1.0f32]
    }
}

/// What the dragged item writes: Sid's bundle as a file address (and a promised one), an address and its path, as a
/// drag from Finder offers.
fn writer_class() -> &'static Class {
    static CLASS: OnceLock<&'static Class> = OnceLock::new();
    CLASS.get_or_init(|| {
        let mut class = ClassDecl::new("SidPermissionBundleWriter", class!(NSObject))
            .expect("Sid registers the bundle writer once");
        if let Some(protocol) = Protocol::get("NSPasteboardWriting") {
            class.add_protocol(protocol);
        }
        // SAFETY: the selectors' arguments and returns follow NSPasteboardWriting.
        unsafe {
            class.add_method(
                sel!(writableTypesForPasteboard:),
                writable_types as extern "C" fn(&Object, Sel, id) -> id,
            );
            class.add_method(
                sel!(pasteboardPropertyListForType:),
                property_list as extern "C" fn(&Object, Sel, id) -> id,
            );
        }
        class.register()
    })
}

extern "C" fn writable_types(_writer: &Object, _selector: Sel, _pasteboard: id) -> id {
    let types = [FILE_URL, URL, PROMISED_FILE_URL, PLAIN_TEXT].map(ns_string);
    // SAFETY: an autoreleased array of the four strings, which AppKit reads at once.
    unsafe { msg_send![class!(NSArray), arrayWithObjects: types.as_ptr() count: types.len()] }
}

extern "C" fn property_list(_writer: &Object, _selector: Sel, kind: id) -> id {
    // SAFETY: the main bundle's address, on the main thread; what is returned is autoreleased.
    unsafe {
        let bundle: id = msg_send![class!(NSBundle), mainBundle];
        let url: id = msg_send![bundle, bundleURL];
        let text: BOOL = msg_send![kind, isEqualToString: ns_string(PLAIN_TEXT)];
        if text == YES {
            msg_send![url, path]
        } else {
            msg_send![url, absoluteString]
        }
    }
}

/// The drag's source: it offers a copy to other apps, keeps the copy whatever keys are held, and hears how the drag
/// ended.
fn source() -> id {
    static CLASS: OnceLock<&'static Class> = OnceLock::new();
    let class = *CLASS.get_or_init(|| {
        let mut class = ClassDecl::new("SidPermissionDragSource", class!(NSObject))
            .expect("Sid registers the permission drag source once");
        if let Some(protocol) = Protocol::get("NSDraggingSource") {
            class.add_protocol(protocol);
        }
        // SAFETY: the selectors' arguments and returns follow NSDraggingSource.
        unsafe {
            class.add_method(
                sel!(draggingSession:sourceOperationMaskForDraggingContext:),
                operations as extern "C" fn(&Object, Sel, id, isize) -> usize,
            );
            class.add_method(
                sel!(ignoreModifierKeysForDraggingSession:),
                ignore_keys as extern "C" fn(&Object, Sel, id) -> BOOL,
            );
            class.add_method(
                sel!(draggingSession:endedAtPoint:operation:),
                ended as extern "C" fn(&Object, Sel, id, NSPoint, usize),
            );
        }
        class.register()
    });
    thread_local! {
        /// A stateless object of the class above, kept for the drags' callbacks.
        static SOURCE: Cell<id> = const { Cell::new(null_mut()) };
    }
    SOURCE.with(|source| {
        if source.get().is_null() {
            // SAFETY: a new object of a registered class, kept for as long as Sid runs.
            source.set(unsafe { msg_send![class, new] });
        }
        source.get()
    })
}

extern "C" fn operations(_source: &Object, _selector: Sel, _session: id, context: isize) -> usize {
    // NSDragOperationCopy to another app (NSDraggingContextOutsideApplication), nothing inside Sid.
    usize::from(context == 0)
}

extern "C" fn ignore_keys(_source: &Object, _selector: Sel, _session: id) -> BOOL {
    YES
}

extern "C" fn ended(
    _source: &Object,
    _selector: Sel,
    _session: id,
    _at: NSPoint,
    operation: usize,
) {
    let panel = DRAGGED_FROM.with(|dragged| dragged.replace(null_mut()));
    if !panel.is_null() {
        // SAFETY: the guide's panel, still open: closing it forgets it first (`forget_panel`).
        unsafe {
            let _: () = msg_send![panel, setIgnoresMouseEvents: NO];
            let _: () = msg_send![panel, setAlphaValue: 1.0f64];
            release_for_gpui(panel);
        }
    }
    OUTCOME.with(|outcome| outcome.set(Some(operation != 0)));
}

/// AppKit kept the button's release for the drag, so GPUI never heard it: it goes on repeating the last move with the
/// button down (its synthetic drag, every 16 ms, even after the window is gone). A release posted at the panel's
/// empty corner, where nothing of the card is, ends that.
///
/// SAFETY: `panel` is the guide's live panel, on the main thread.
unsafe fn release_for_gpui(panel: id) {
    unsafe {
        let number: isize = msg_send![panel, windowNumber];
        let process: id = msg_send![class!(NSProcessInfo), processInfo];
        let timestamp: f64 = msg_send![process, systemUptime];
        let release: id = msg_send![class!(NSEvent), mouseEventWithType: NSLeftMouseUp as usize
            location: NSPoint::new(1., 1.) modifierFlags: 0usize timestamp: timestamp
            windowNumber: number context: nil eventNumber: 0isize clickCount: 1isize pressure: 0.0f32];
        if release != nil {
            let app: id = msg_send![class!(NSApplication), sharedApplication];
            let _: () = msg_send![app, postEvent: release atStart: NO];
        }
    }
}
