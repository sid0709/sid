//! The macOS share sheet: NSSharingServicePicker offers the page address to the system's services.

use std::io;

use cocoa::{
    base::{BOOL, YES, id, nil},
    foundation::{NSPoint, NSRect, NSSize, NSString},
};
use gpui::{App, Window};
use objc::{class, msg_send, sel, sel_impl};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// Shows the picker below the top edge of the window's content view, where the toolbar is.
pub(super) fn show(
    window: &mut Window,
    _title: &str,
    address: &str,
    _cx: &mut App,
) -> io::Result<()> {
    let handle = HasWindowHandle::window_handle(&*window)
        .map_err(|error| io::Error::other(error.to_string()))?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return Err(io::Error::other("The window has no AppKit view."));
    };
    let view = handle.ns_view.as_ptr() as id;
    // SAFETY: The window handler runs on the AppKit main thread, and the content view lives
    // as long as the window. The objects below are autoreleased, so AppKit keeps them.
    unsafe {
        let text: id = msg_send![NSString::alloc(nil).init_str(address), autorelease];
        let url: id = msg_send![class!(NSURL), URLWithString: text];
        if url == nil {
            return Err(io::Error::other("The address is not a valid web address."));
        }
        let items: id = msg_send![class!(NSArray), arrayWithObject: url];
        let picker: id = msg_send![class!(NSSharingServicePicker), alloc];
        let picker: id = msg_send![picker, initWithItems: items];
        let picker: id = msg_send![picker, autorelease];
        let bounds: NSRect = msg_send![view, bounds];
        let flipped: BOOL = msg_send![view, isFlipped];
        // NSMinYEdge (1) and NSMaxYEdge (3) are the edges the picker can open from.
        let (y, edge) = if flipped == YES {
            (0.0, 3_usize)
        } else {
            (bounds.size.height - 1.0, 1_usize)
        };
        let anchor = NSRect::new(
            NSPoint::new((bounds.size.width - 80.0).max(0.0), y),
            NSSize::new(1.0, 1.0),
        );
        let _: () = msg_send![picker, showRelativeToRect: anchor ofView: view preferredEdge: edge];
    }
    Ok(())
}
