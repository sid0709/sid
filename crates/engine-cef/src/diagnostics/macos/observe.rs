//! The notifications AppKit posts about Sid's windows, its native menus, the app and the Spaces,
//! turned into lines of the log and into a look at the windows (`windows::check`) after each change
//! that can take a window out of sight. One observer, made once and kept for the app's life.
//!
//! A native menu (a page's `<select>`, a context menu) runs its own loop on the main thread while
//! it is open, and takes the keyboard even when another app is in front. Its opening and closing
//! are written with whether Sid was in front and whose it is, and `MENUS_OPEN` tells the watchdog
//! that one is open. One that a program's input opened is closed at once, from inside its loop
//! (`host/macos/native_menus.rs`).

use std::{
    cell::{Cell, RefCell},
    sync::{
        OnceLock,
        atomic::{AtomicU32, AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use cocoa::{
    base::{BOOL, YES, id, nil},
    foundation::{NSAutoreleasePool as _, NSString},
};
use objc::{
    class,
    declare::ClassDecl,
    msg_send,
    runtime::{Class, Object, Sel},
    sel, sel_impl,
};

use super::{spaces::text, windows};
use crate::{
    diagnostics::{line, uptime_ms},
    host::macos::native_menus::{self, Opener},
};

/// How many native menus are open now: the watchdog reads it from its own thread.
pub(crate) static MENUS_OPEN: AtomicU32 = AtomicU32::new(0);
/// When the first of the menus open now opened (`uptime_ms`).
pub(crate) static MENU_SINCE_MS: AtomicU64 = AtomicU64::new(0);

const WINDOW_NOTES: [(&str, &str); 5] = [
    ("NSWindowDidChangeOcclusionStateNotification", "occlusion"),
    ("NSWindowDidMiniaturizeNotification", "was minimized"),
    (
        "NSWindowDidDeminiaturizeNotification",
        "came back from the Dock",
    ),
    (
        "NSWindowDidChangeScreenNotification",
        "moved to another screen",
    ),
    ("NSWindowWillCloseNotification", "closing"),
];
const MENU_BEGAN: &str = "NSMenuDidBeginTrackingNotification";
const MENU_ENDED: &str = "NSMenuDidEndTrackingNotification";
const APP_NOTES: [(&str, &str); 5] = [
    ("NSApplicationDidHideNotification", "Sid was hidden"),
    ("NSApplicationDidUnhideNotification", "Sid was shown again"),
    (
        "NSApplicationDidBecomeActiveNotification",
        "Sid came to the front",
    ),
    (
        "NSApplicationDidResignActiveNotification",
        "another app came to the front",
    ),
    (
        "NSApplicationDidChangeScreenParametersNotification",
        "the screens changed",
    ),
];
const SPACE_NOTE: &str = "NSWorkspaceActiveSpaceDidChangeNotification";
/// `NSRunLoopCommonModes`, and `NSEventTrackingRunLoopMode`, the mode a menu's own loop runs in:
/// a look asked for, or a menu's close, runs while a menu tracks.
const MODES: [&str; 2] = ["kCFRunLoopCommonModes", "NSEventTrackingRunLoopMode"];
/// How soon after a change the windows are looked at: changes come in bursts.
const SOON: f64 = 0.2;
/// When the windows are looked at after a native menu opened: the window server moved Sid's
/// windows out of their Space 0.15 s after one appeared on 2026-12-20.
const AFTER_MENU: [f64; 2] = [0.5, 3.0];

thread_local! {
    /// The menus tracking now, with when each began, to say how long it stayed open.
    static MENUS: RefCell<Vec<(usize, Instant)>> = const { RefCell::new(Vec::new()) };
    /// A look is asked for and has not run yet, and what asked for it last.
    static ASKED: Cell<Option<&'static str>> = const { Cell::new(None) };
}

/// The observer, made once and never released, as a number: a look asked for from outside a
/// notification (`look_again`) is run by it.
static OBSERVER: OnceLock<usize> = OnceLock::new();

/// Starts listening. On the main thread, once.
pub(super) fn install() {
    OBSERVER.get_or_init(|| {
        // SAFETY: AppKit's notification centers on the main thread. The observer is never
        // released, so the centers, which do not keep it, never call a freed object.
        unsafe {
            let observer: id = msg_send![observer_class(), new];
            let center: id = msg_send![class!(NSNotificationCenter), defaultCenter];
            for (name, _) in WINDOW_NOTES {
                observe(center, observer, sel!(windowNote:), name);
            }
            observe(center, observer, sel!(menuNote:), MENU_BEGAN);
            observe(center, observer, sel!(menuNote:), MENU_ENDED);
            for (name, _) in APP_NOTES {
                observe(center, observer, sel!(appNote:), name);
            }
            let workspace: id = msg_send![class!(NSWorkspace), sharedWorkspace];
            let spaces: id = msg_send![workspace, notificationCenter];
            observe(spaces, observer, sel!(spaceNote:), SPACE_NOTE);
            observer as usize
        }
    });
}

/// SAFETY: `center` and `observer` are live; on the main thread.
unsafe fn observe(center: id, observer: id, selector: Sel, name: &str) {
    // SAFETY: as the caller says; the center copies the name, released here.
    unsafe {
        let name = NSString::alloc(nil).init_str(name);
        let _: () =
            msg_send![center, addObserver: observer selector: selector name: name object: nil];
        let _: () = msg_send![name, release];
    }
}

fn observer_class() -> &'static Class {
    static CLASS: OnceLock<&'static Class> = OnceLock::new();
    CLASS.get_or_init(|| {
        let mut class = ClassDecl::new("SidDiagnosticsObserver", class!(NSObject))
            .expect("register Sid's diagnostics observer");
        // SAFETY: Each method has the signature of a notification's or a delayed perform's selector.
        unsafe {
            class.add_method(
                sel!(windowNote:),
                window_note as extern "C" fn(&Object, Sel, id),
            );
            class.add_method(
                sel!(menuNote:),
                menu_note as extern "C" fn(&Object, Sel, id),
            );
            class.add_method(sel!(appNote:), app_note as extern "C" fn(&Object, Sel, id));
            class.add_method(
                sel!(spaceNote:),
                space_note as extern "C" fn(&Object, Sel, id),
            );
            class.add_method(
                sel!(lookSoon:),
                look_soon as extern "C" fn(&Object, Sel, id),
            );
            class.add_method(
                sel!(lookAfterMenu:),
                look_after_menu as extern "C" fn(&Object, Sel, id),
            );
            class.add_method(
                sel!(lookAgain:),
                look_again_now as extern "C" fn(&Object, Sel, id),
            );
            class.add_method(
                sel!(closeMenu:),
                close_menu as extern "C" fn(&Object, Sel, id),
            );
        }
        class.register()
    })
}

/// The name of a notification.
fn name_of(note: id) -> String {
    // SAFETY: The live notification AppKit passed to the observer.
    unsafe { text(msg_send![note, name]) }
}

fn label(table: &[(&str, &'static str)], name: &str) -> Option<&'static str> {
    table
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, label)| *label)
}

/// Runs `selector` on `observer` with `object` after `delay` seconds, also while a menu tracks.
/// The run loop keeps both until then.
///
/// SAFETY: `observer` is the live observer and `object` live or nil, on the main thread.
unsafe fn later(observer: id, selector: Sel, object: id, delay: f64) {
    // SAFETY: as the caller says; the array and its strings are autoreleased into AppKit's pool.
    unsafe {
        let modes: id = msg_send![class!(NSMutableArray), array];
        for mode in MODES {
            let mode = NSString::alloc(nil).init_str(mode).autorelease();
            let _: () = msg_send![modes, addObject: mode];
        }
        let _: () = msg_send![observer, performSelector: selector withObject: object afterDelay: delay inModes: modes];
    }
}

/// One more look at the windows `delay` from now (`rescue.rs`). On the main thread.
pub(super) fn look_again(delay: Duration) {
    if let Some(observer) = OBSERVER.get() {
        // SAFETY: The observer is never released; on the main thread.
        unsafe { later(*observer as id, sel!(lookAgain:), nil, delay.as_secs_f64()) };
    }
}

/// One look at the windows a moment from now, for however many changes ask for it meanwhile.
fn soon(observer: &Object, reason: &'static str) {
    let asked = ASKED.with(|asked| asked.replace(Some(reason)).is_some());
    if !asked {
        // SAFETY: The observer AppKit called, on the main thread.
        unsafe { later(observer as *const Object as id, sel!(lookSoon:), nil, SOON) };
    }
}

extern "C" fn look_soon(_: &Object, _: Sel, _: id) {
    if let Some(reason) = ASKED.with(|asked| asked.take()) {
        windows::check(reason);
    }
}

extern "C" fn look_after_menu(_: &Object, _: Sel, _: id) {
    windows::check("a native menu opened");
}

extern "C" fn look_again_now(_: &Object, _: Sel, _: id) {
    windows::check("a window in no Space was looked at again");
}

extern "C" fn close_menu(_: &Object, _: Sel, menu: id) {
    // SAFETY: The menu the run loop kept for this call, on the main thread.
    unsafe { native_menus::close(menu) };
}

extern "C" fn window_note(observer: &Object, _: Sel, note: id) {
    // SAFETY: The notification's object is the window it is about.
    let window: id = unsafe { msg_send![note, object] };
    if window.is_null() {
        return;
    }
    match label(&WINDOW_NOTES, &name_of(note)) {
        Some("occlusion") => {
            // SAFETY: The live window of the notification, on the main thread.
            unsafe { windows::occlusion(window) };
            soon(observer, "an occlusion change");
        }
        Some(what) => {
            // SAFETY: as above.
            unsafe { windows::event(window, what) };
            soon(observer, what);
        }
        None => {}
    }
}

extern "C" fn menu_note(observer: &Object, _: Sel, note: id) {
    // SAFETY: The notification's object is the menu it is about.
    let menu: id = unsafe { msg_send![note, object] };
    if name_of(note) == MENU_BEGAN {
        let first = MENUS.with_borrow_mut(|menus| {
            menus.push((menu as usize, Instant::now()));
            menus.len() == 1
        });
        if first {
            MENU_SINCE_MS.store(uptime_ms(), Ordering::Relaxed);
        }
        MENUS_OPEN.fetch_add(1, Ordering::Relaxed);
        let opener = native_menus::opener_now();
        let observer = observer as *const Object as id;
        if opener == Opener::Program && !menu.is_null() {
            // Closed as soon as its own loop runs, from inside it, as Chromium closes a page's
            // menu: closed from here, before that loop began, it could still open and stay.
            // SAFETY: The observer AppKit called and the menu of the notification, on the main
            // thread.
            unsafe { later(observer, sel!(closeMenu:), menu, 0.0) };
        }
        line("menu", &opened(menu, opener));
        for delay in AFTER_MENU {
            // SAFETY: The observer AppKit called, on the main thread.
            unsafe { later(observer, sel!(lookAfterMenu:), nil, delay) };
        }
    } else {
        let began = MENUS.with_borrow_mut(|menus| {
            let at = menus.iter().position(|(open, _)| *open == menu as usize)?;
            Some(menus.remove(at).1)
        });
        let _ = MENUS_OPEN.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |open| {
            Some(open.saturating_sub(1))
        });
        let open = began.map_or(0.0, |began| began.elapsed().as_secs_f64());
        line("menu", &format!("the native menu closed after {open:.1} s"));
        // A moment later, out of AppKit's notification: the look may order a window out and in
        // (`rescue.rs`), which is not for the middle of a menu's ending.
        soon(observer, "a native menu closed");
    }
}

/// `a native menu opened: no title, 13 items; Sid is not in front, so the menu takes the keyboard
/// from com.example.app; a program's input opened it (the agent's), so Sid closes it at once`. A
/// menu's items are never written: a page's are what the page lists.
fn opened(menu: id, opener: Opener) -> String {
    let whose = match opener {
        Opener::Program => "a program's input opened it (the agent's), so Sid closes it at once",
        Opener::Person => "the person opened it",
        Opener::Unknown => "neither a program's input nor a press of the person's came just before",
    };
    format!("{}; {whose}", opened_where(menu))
}

fn opened_where(menu: id) -> String {
    // SAFETY: The live menu of the notification and the app's properties, on the main thread.
    unsafe {
        let title = if menu.is_null() {
            String::new()
        } else {
            text(msg_send![menu, title])
        };
        let items: isize = if menu.is_null() {
            0
        } else {
            msg_send![menu, numberOfItems]
        };
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let active: BOOL = msg_send![app, isActive];
        let title = if title.is_empty() {
            "no title".to_owned()
        } else {
            format!("“{title}”")
        };
        if active == YES {
            format!("a native menu opened: {title}, {items} items; Sid is in front")
        } else {
            let workspace: id = msg_send![class!(NSWorkspace), sharedWorkspace];
            let front: id = msg_send![workspace, frontmostApplication];
            let front = if front.is_null() {
                "the app in front".to_owned()
            } else {
                text(msg_send![front, bundleIdentifier])
            };
            format!(
                "a native menu opened: {title}, {items} items; Sid is not in front, so the menu \
                 takes the keyboard from {front}"
            )
        }
    }
}

extern "C" fn app_note(observer: &Object, _: Sel, note: id) {
    if let Some(what) = label(&APP_NOTES, &name_of(note)) {
        line("app", what);
        soon(observer, what);
    }
}

extern "C" fn space_note(observer: &Object, _: Sel, _: id) {
    line("space", "the Space in front changed");
    soon(observer, "a change of Space");
}
