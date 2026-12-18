//! Chromium's occlusion checker after Chromium has shut down.
//!
//! Chromium works out which windows are covered in one object (`WebContentsOcclusionCheckerMac`,
//! made once for the app), which hears window notifications and recomputes on an AppKit timer
//! (`performSelector:withObject:afterDelay:`). Each pass first asks the content client, which
//! `CefShutdown` frees. Sid's AppKit loop runs on for a moment after that, until Sid quits, and a
//! pass that comes then reads the freed client and ends Sid in a crash. A pass can also be asked
//! for during the shutdown without any notification: a page's view that leaves a covered window
//! asks for one (`-[WebContentsViewCocoa viewWillMoveToWindow:]`). So before Chromium shuts down,
//! the checker hears no more, its pending pass is called off, and a pass does nothing from then on.
//!
//! The checker is read through `+sharedOcclusionChecker`, which does not make one. It gives the
//! address of the variable that holds the checker (`WebContentsOcclusionCheckerMac* __strong*`),
//! not the checker: taken for the checker, that address stopped nothing, and the crash went on.

#![allow(unexpected_cfgs)]

use cocoa::base::{id, nil};
use objc::{
    class,
    declare::MethodImplementation,
    msg_send,
    runtime::{Class, Method, Object, Sel, method_setImplementation},
    sel, sel_impl,
};

/// The checker's class, by the names Chromium has given it.
const CHECKERS: [&str; 2] = [
    "WebContentsOcclusionCheckerMac",
    "WindowOcclusionCheckerMac",
];

/// Makes Chromium's occlusion checker deaf and idle. Called on the main thread right before
/// `CefShutdown`; nothing happens where Chromium has no such checker.
pub(crate) fn stop_occlusion_checker() {
    for name in CHECKERS {
        if let Some(class) = Class::get(name) {
            stop(class);
        }
    }
}

/// Stops the checker `class` has made, if any, and makes the class's pass do nothing.
fn stop(class: &Class) {
    if let Some(checker) = shared_checker(class) {
        // SAFETY: NSObject's and the notification centres' own methods on the main thread; the
        // checker, made once and kept by Chromium for the app's life, is only asked about.
        unsafe {
            let center: id = msg_send![class!(NSNotificationCenter), defaultCenter];
            let _: () = msg_send![center, removeObserver: checker];
            let workspace: id = msg_send![class!(NSWorkspace), sharedWorkspace];
            let workspace_center: id = msg_send![workspace, notificationCenter];
            let _: () = msg_send![workspace_center, removeObserver: checker];
            let _: () =
                msg_send![class!(NSObject), cancelPreviousPerformRequestsWithTarget: checker];
        }
    }
    skip_passes(class);
}

/// The checker `class` has made, or `None` while it has made none. Chromium's
/// `+sharedOcclusionChecker` gives the address of the variable holding it; a method that gives
/// the checker itself is read as that, and one that gives anything else is left alone.
fn shared_checker(class: &Class) -> Option<id> {
    let method = class
        .metaclass()
        .instance_method(sel!(sharedOcclusionChecker))?;
    if method.arguments_count() != 2 {
        return None;
    }
    let returned = method.return_type();
    // The type, without the qualifiers (`const`, `in`, `out`, …) an encoding may start with.
    let kind = returned
        .as_str()
        .trim_start_matches(['r', 'n', 'N', 'o', 'O', 'R', 'V']);
    // SAFETY: A class method that takes no arguments and returns what its encoding says: the
    // address of an object variable (`^@`) or an object (`@`).
    let checker: id = unsafe {
        match kind {
            "^@" => {
                let slot: *mut id = msg_send![class, sharedOcclusionChecker];
                if slot.is_null() { nil } else { *slot }
            }
            "@" => msg_send![class, sharedOcclusionChecker],
            _ => nil,
        }
    };
    (checker != nil).then_some(checker)
}

/// From now on the checker's pass returns at once. A pass asked for during the shutdown, or after
/// it, would read what the shutdown frees. Left as it is when the pass is not `- (void)pass`.
fn skip_passes(class: &Class) {
    let Some(method) = class.instance_method(sel!(performOcclusionStateUpdates)) else {
        return;
    };
    if method.arguments_count() != 2 || method.return_type().as_str() != "v" {
        return;
    }
    let skip = skip_pass as extern "C" fn(&Object, Sel);
    // SAFETY: The replacement takes and returns what the pass does (nothing but its receiver and
    // selector). It is set on the main thread, which runs the passes, so none is running now.
    unsafe {
        method_setImplementation(method as *const Method as *mut Method, skip.imp());
    }
}

extern "C" fn skip_pass(_: &Object, _: Sel) {}

#[cfg(test)]
mod tests;
