//! The source of a drag of a finished download, with a real file URL on the pasteboard.

use std::{ffi::CString, os::unix::ffi::OsStrExt as _, path::Path, sync::OnceLock};

use cocoa::{
    appkit::NSEventType::NSLeftMouseDragged,
    base::{BOOL, NO, YES, id, nil},
    foundation::{NSPoint, NSRect, NSSize},
};
use objc::{
    class,
    declare::ClassDecl,
    msg_send,
    runtime::{Class, Object, Protocol, Sel},
    sel, sel_impl,
};

pub(super) fn begin(view: id, path: &Path) -> bool {
    let Ok(path) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: This is the live source view, on CEF's AppKit UI thread. The URL and the
    // dragging item are retained by AppKit for the drag.
    unsafe {
        let pressed: usize = msg_send![class!(NSEvent), pressedMouseButtons];
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let active: BOOL = msg_send![app, isActive];
        let window: id = msg_send![view, window];
        if pressed & 1 == 0 || active != YES || window.is_null() {
            return false;
        }
        let event = drag_event(app, window);
        if event.is_null() {
            return false;
        }
        let url: id = msg_send![class!(NSURL), fileURLWithFileSystemRepresentation: path.as_ptr()
            isDirectory: NO relativeToURL: nil];
        if url.is_null() {
            return false;
        }
        let filename: id = msg_send![url, path];
        let workspace: id = msg_send![class!(NSWorkspace), sharedWorkspace];
        let icon: id = msg_send![workspace, iconForFile: filename];
        let item: id = msg_send![class!(NSDraggingItem), alloc];
        let item: id = msg_send![item, initWithPasteboardWriter: url];
        if item.is_null() {
            return false;
        }
        let point: NSPoint = msg_send![event, locationInWindow];
        let point: NSPoint = msg_send![view, convertPoint: point fromView: nil];
        let bounds = NSRect::new(
            NSPoint::new(point.x - 16., point.y - 16.),
            NSSize::new(32., 32.),
        );
        let _: () = msg_send![item, setDraggingFrame: bounds contents: icon];
        let items: id = msg_send![class!(NSArray), arrayWithObject: item];
        let _: () = msg_send![item, release];
        let session: id =
            msg_send![view, beginDraggingSessionWithItems: items event: event source: source()];
        !session.is_null()
    }
}

fn drag_event(app: id, window: id) -> id {
    // SAFETY: Both objects are live on the AppKit thread. The renderer may report its
    // drag after the native input callback returns, so supply that window and pointer
    // explicitly if AppKit's current event is no longer the originating dragged event.
    unsafe {
        let current: id = msg_send![app, currentEvent];
        let kind: usize = msg_send![current, type];
        let current_window: id = msg_send![current, window];
        if kind == NSLeftMouseDragged as usize && current_window == window {
            return current;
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

fn source() -> id {
    static CLASS: OnceLock<&'static Class> = OnceLock::new();
    CLASS.get_or_init(|| {
        let mut class = ClassDecl::new("SidDownloadDragSource", class!(NSObject))
            .expect("Sid registers the download drag source once");
        if let Some(protocol) = Protocol::get("NSDraggingSource") {
            class.add_protocol(protocol);
        }
        // SAFETY: The selector's arguments and return follow NSDraggingSource's signature.
        unsafe {
            class.add_method(
                sel!(draggingSession:sourceOperationMaskForDraggingContext:),
                drag_operations as extern "C" fn(&Object, Sel, id, isize) -> usize,
            );
        }
        class.register()
    });
    // Keep the stateless delegate alive for the platform session's callbacks.
    thread_local! {
        static SOURCE: id = unsafe { msg_send![*CLASS.get().expect("drag source class"), new] };
    }
    SOURCE.with(|source| *source)
}

extern "C" fn drag_operations(
    _source: &Object,
    _selector: Sel,
    _session: id,
    context: isize,
) -> usize {
    // NSDragOperationCopy and NSDraggingContextOutsideApplication.
    usize::from(context == 0)
}
