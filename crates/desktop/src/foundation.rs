//! The few values of Apple's Foundation that the app's readers of files pass to the system's frameworks, and the pool that
//! holds what those give back.

use std::{
    ffi::{CStr, c_char},
    path::Path,
};

use cocoa::{
    base::{id, nil},
    foundation::{NSAutoreleasePool, NSString},
};
use objc::{class, msg_send, sel, sel_impl};

/// Objective-C objects made on this value's thread go when it does.
pub(crate) struct Pool(id);

impl Pool {
    pub(crate) fn new() -> Self {
        // SAFETY: a new pool, drained by this value on the same thread.
        Self(unsafe { msg_send![class!(NSAutoreleasePool), new] })
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        // SAFETY: the pool made in `new`, drained once.
        unsafe {
            let _: () = msg_send![self.0, drain];
        }
    }
}

/// # Safety
/// An autorelease pool is in place.
pub(crate) unsafe fn nsstring(text: &str) -> id {
    // SAFETY: a Foundation string, autoreleased.
    unsafe { NSString::alloc(nil).init_str(text).autorelease() }
}

/// # Safety
/// An autorelease pool is in place.
pub(crate) unsafe fn file_url(path: &Path) -> id {
    // SAFETY: a Foundation URL, autoreleased.
    unsafe { msg_send![class!(NSURL), fileURLWithPath: nsstring(&path.to_string_lossy())] }
}

/// # Safety
/// Every key and value is a live Objective-C object, and an autorelease pool is in place.
pub(crate) unsafe fn dictionary(entries: &[(id, id)]) -> id {
    // SAFETY: an autoreleased mutable dictionary filled with the live objects given.
    unsafe {
        let made: id = msg_send![class!(NSMutableDictionary), dictionary];
        for &(key, value) in entries {
            let _: () = msg_send![made, setObject: value forKey: key];
        }
        made
    }
}

/// # Safety
/// `value` is a live `NSString`.
pub(crate) unsafe fn string(value: id) -> String {
    // SAFETY: `UTF8String` is a NUL-terminated string that lives as long as the pool.
    unsafe {
        let bytes: *const c_char = msg_send![value, UTF8String];
        if bytes.is_null() {
            return String::new();
        }
        CStr::from_ptr(bytes).to_string_lossy().into_owned()
    }
}
