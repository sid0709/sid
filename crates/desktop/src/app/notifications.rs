//! Web notifications shown in Notification Center through UserNotifications.

use std::{
    sync::{
        Once,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use block::{Block, ConcreteBlock};
use cocoa::{
    base::{BOOL, id, nil},
    foundation::NSString,
};
use objc::{
    class,
    declare::ClassDecl,
    msg_send,
    runtime::{Class, Object, Protocol, Sel},
    sel, sel_impl,
};

#[link(name = "UserNotifications", kind = "framework")]
unsafe extern "C" {}

/// UNAuthorizationOptionSound | UNAuthorizationOptionAlert.
const AUTHORIZATION: usize = 6;
/// UNNotificationPresentationOptionList | UNNotificationPresentationOptionBanner.
const PRESENTATION: usize = 24;

/// Shows a site's notification, with the site's host under the title so a page cannot pass its
/// text off as another site's or Sid's own. `group` names notifications that replace each
/// other, as a web notification's tag does; without it each notification stands alone.
pub(crate) fn show(site: &str, title: &str, body: &str, group: Option<&str>) {
    static UNAVAILABLE: Once = Once::new();
    static SETUP: Once = Once::new();
    // UNUserNotificationCenter raises an exception in a process without a bundle identifier,
    // such as a build run outside the app bundle.
    let center = Class::get("UNUserNotificationCenter").filter(|_| has_bundle_identifier());
    let Some(center) = center else {
        UNAVAILABLE.call_once(|| {
            eprintln!("Sid: Web notifications need the Sid app bundle, so this one was not shown.");
        });
        return;
    };
    let identifier = group.map_or_else(
        || {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let launched = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |time| time.as_nanos());
            format!("sid.{launched}.{}", NEXT.fetch_add(1, Ordering::Relaxed))
        },
        |group| format!("sid.tag.{group}"),
    );
    // SAFETY: Window polls run on the AppKit main thread. The content is released after the
    // request copies it, and the other objects are autoreleased.
    unsafe {
        let center: id = msg_send![center, currentNotificationCenter];
        SETUP.call_once(|| set_up(center));
        let content: id = msg_send![class!(UNMutableNotificationContent), new];
        let _: () = msg_send![content, setTitle: string(title)];
        let _: () = msg_send![content, setSubtitle: string(site)];
        let _: () = msg_send![content, setBody: string(body)];
        let request: id = msg_send![
            class!(UNNotificationRequest),
            requestWithIdentifier: string(&identifier)
            content: content
            trigger: nil
        ];
        let _: () = msg_send![center, addNotificationRequest: request withCompletionHandler: nil];
        let _: () = msg_send![content, release];
    }
}

/// Asks for permission once, and installs a delegate so notifications also show while Sid is
/// the active app; by default macOS shows them only for apps in the background.
///
/// # Safety
/// Must run on the main thread with a valid notification center.
unsafe fn set_up(center: id) {
    // SAFETY: The completion handler parameter is not nullable, so it gets an empty block,
    // which the center copies. The delegate lives for the process: the center holds it weakly.
    unsafe {
        let answered = ConcreteBlock::new(|_granted: BOOL, _error: id| {}).copy();
        let _: () = msg_send![
            center,
            requestAuthorizationWithOptions: AUTHORIZATION
            completionHandler: &*answered
        ];
        if let Some(delegate) = delegate() {
            let _: () = msg_send![center, setDelegate: delegate];
        }
    }
}

fn delegate() -> Option<id> {
    let mut declaration = ClassDecl::new("SidNotificationDelegate", class!(NSObject))?;
    if let Some(protocol) = Protocol::get("UNUserNotificationCenterDelegate") {
        declaration.add_protocol(protocol);
    }
    // SAFETY: The method matches the delegate selector's signature: two objects and a block.
    unsafe {
        declaration.add_method(
            sel!(userNotificationCenter:willPresentNotification:withCompletionHandler:),
            will_present as extern "C" fn(&Object, Sel, id, id, id),
        );
    }
    let class = declaration.register();
    // SAFETY: A plain NSObject subclass; the new instance is owned here and never released.
    Some(unsafe { msg_send![class, new] })
}

extern "C" fn will_present(_: &Object, _: Sel, _center: id, _notification: id, handler: id) {
    let handler = handler.cast::<Block<(usize,), ()>>();
    if !handler.is_null() {
        // SAFETY: UserNotifications passes its completion block, which takes the options.
        unsafe { (*handler).call((PRESENTATION,)) };
    }
}

fn has_bundle_identifier() -> bool {
    // SAFETY: NSBundle's main bundle and its identifier are read-only lookups.
    unsafe {
        let bundle: id = msg_send![class!(NSBundle), mainBundle];
        let identifier: id = msg_send![bundle, bundleIdentifier];
        identifier != nil
    }
}

/// # Safety
/// The returned string is autoreleased, so it must be used within the current pool.
unsafe fn string(text: &str) -> id {
    // SAFETY: NSString copies the text; autorelease hands ownership to the current pool.
    unsafe { msg_send![NSString::alloc(nil).init_str(text), autorelease] }
}
