use cocoa::{
    base::{id, nil},
    foundation::{NSAutoreleasePool, NSString},
};
use objc::{class, msg_send, sel, sel_impl};

pub(crate) fn is_default() -> Option<bool> {
    // SAFETY: These are AppKit/Foundation lookups inside an autorelease pool.
    // The objects returned are valid for the duration of the pool.
    unsafe {
        let pool: id = msg_send![class!(NSAutoreleasePool), new];
        let answer = lookup();
        let _: () = msg_send![pool, drain];
        answer
    }
}

fn lookup() -> Option<bool> {
    // SAFETY: The selectors take the documented object types. A nil result is
    // checked before using it as a method argument.
    unsafe {
        let main: id = msg_send![class!(NSBundle), mainBundle];
        let bundle_id: id = msg_send![main, bundleIdentifier];
        if bundle_id == nil {
            return None;
        }
        let workspace: id = msg_send![class!(NSWorkspace), sharedWorkspace];
        for scheme in ["http://example.com/", "https://example.com/"] {
            let text = NSString::alloc(nil).init_str(scheme).autorelease();
            let address: id = msg_send![class!(NSURL), URLWithString: text];
            let application: id = msg_send![workspace, URLForApplicationToOpenURL: address];
            if application == nil {
                return Some(false);
            }
            let bundle: id = msg_send![class!(NSBundle), bundleWithURL: application];
            let chosen: id = msg_send![bundle, bundleIdentifier];
            let same: bool = msg_send![bundle_id, isEqualToString: chosen];
            if !same {
                return Some(false);
            }
        }
        Some(true)
    }
}
