//! Chromium's occlusion checker after Chromium has shut down.
//!
//! Chromium works out which windows are covered in one object (`WebContentsOcclusionCheckerMac`,
//! made once for the app), which hears window notifications and recomputes on an AppKit timer
//! (`performSelector:withObject:afterDelay:`). Each pass first asks the content client, which
//! `CefShutdown` frees. Sid's AppKit loop runs on for a moment after that, until Sid quits, and a
//! pass that comes then reads the freed client and ends Sid in a crash. So before Chromium shuts
//! down, the checker hears no more and its pending pass is called off.

#![allow(unexpected_cfgs)]

use cocoa::base::{id, nil};
use objc::{
    class, msg_send,
    runtime::{BOOL, Class, NO},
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
        let Some(class) = Class::get(name) else {
            continue;
        };
        // SAFETY: Class methods and NSObject's own on the main thread; the checker, made once and
        // kept by Chromium for the app's life, is only asked about.
        unsafe {
            let shared: BOOL = msg_send![class, respondsToSelector: sel!(sharedOcclusionChecker)];
            if shared == NO {
                continue;
            }
            let checker: id = msg_send![class, sharedOcclusionChecker];
            if checker == nil {
                continue;
            }
            let center: id = msg_send![class!(NSNotificationCenter), defaultCenter];
            let _: () = msg_send![center, removeObserver: checker];
            let workspace: id = msg_send![class!(NSWorkspace), sharedWorkspace];
            let workspace_center: id = msg_send![workspace, notificationCenter];
            let _: () = msg_send![workspace_center, removeObserver: checker];
            let _: () =
                msg_send![class!(NSObject), cancelPreviousPerformRequestsWithTarget: checker];
        }
    }
}
