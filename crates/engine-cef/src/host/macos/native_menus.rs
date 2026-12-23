//! Closes a native menu that a page opens for a program, as soon as it opens: the agent's click on
//! a dropdown, or its key that opens one. Chromium shows a page's `<select>` list, and its context
//! menu, as a native menu, which runs its own loop on the main thread until it closes and takes
//! the keyboard from the app in front. While one was open Sid did no other work, the agent's next
//! input waited for nothing, and the person's typing in another app went to the menu (2026-12-20,
//! and again 2026-12-21: four lists open 2.5 to 16 s each). The agent's model is told that a click
//! on a dropdown gives it the focus and opens no list, and that it picks an option with "choose"
//! (sid-harness `prompts/image/actions.md`): closed at once, the list leaves the dropdown focused, as that says.
//! A menu the person opens stays: a press of theirs a moment before makes it theirs.

use std::{
    cell::Cell,
    time::{Duration, Instant},
};

use cocoa::base::{BOOL, YES, id};
use objc::{class, msg_send, runtime::Class, sel, sel_impl};

/// How long after a program's mouse or key event a menu that opens is the program's.
const FOR_PROGRAM: Duration = Duration::from_millis(2500);
/// How long after the person pressed or let go of a mouse button or a key in Sid a menu that
/// opens is theirs, in seconds.
const FOR_PERSON: f64 = 1.0;
/// The `NSEventType`s of a press or a release: the left mouse button down and up (1, 2), the
/// right (3, 4), a key (10, 11) and the other mouse buttons (25, 26).
const PRESSES: [usize; 8] = [1, 2, 3, 4, 10, 11, 25, 26];

thread_local! {
    /// When a program last sent a page a mouse or key event.
    static PROGRAM_INPUT: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Whose a native menu that opens is.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Opener {
    /// A program sent a page a mouse or key event a moment ago, and the person pressed nothing in
    /// Sid: the menu is closed as soon as it opens.
    Program,
    /// The person pressed or let go of a mouse button or a key in Sid a moment ago, or holds a
    /// mouse button down.
    Person,
    /// Neither: the menu stays.
    Unknown,
}

/// A program sent a page a mouse or key event (`Page::agent_request`): the agent's input, a
/// routine's. On the main thread.
pub(crate) fn program_input() {
    PROGRAM_INPUT.set(Some(Instant::now()));
}

/// Whose the native menu that opens now is. On the main thread, as the menu begins.
pub(crate) fn opener_now() -> Opener {
    // SAFETY: AppKit's current event, the clock it is timed by and the mouse's buttons, read on
    // the main thread.
    let (pressed_ago, held) = unsafe { (press_age(), buttons_held()) };
    decide(
        PROGRAM_INPUT.get().map(|at| at.elapsed()),
        pressed_ago,
        held,
    )
}

/// Whose a menu is, from how long ago a program sent its last event, how long ago the person
/// pressed or let go of something in Sid (seconds), and whether a mouse button is held.
fn decide(program_ago: Option<Duration>, pressed_ago: Option<f64>, held: bool) -> Opener {
    if held || pressed_ago.is_some_and(|ago| (0.0..FOR_PERSON).contains(&ago)) {
        Opener::Person
    } else if program_ago.is_some_and(|ago| ago < FOR_PROGRAM) {
        Opener::Program
    } else {
        Opener::Unknown
    }
}

/// How long ago AppKit's current event was a press or a release, in seconds; `None` when it is
/// another kind of event, or there is none.
///
/// SAFETY: On the main thread.
unsafe fn press_age() -> Option<f64> {
    // SAFETY: as the caller says; the event belongs to AppKit and is only read.
    unsafe {
        let app: id = msg_send![class!(NSApplication), sharedApplication];
        let event: id = msg_send![app, currentEvent];
        if event.is_null() {
            return None;
        }
        let kind: usize = msg_send![event, type];
        if !PRESSES.contains(&kind) {
            return None;
        }
        let at: f64 = msg_send![event, timestamp];
        let info: id = msg_send![class!(NSProcessInfo), processInfo];
        let now: f64 = msg_send![info, systemUptime];
        Some(now - at)
    }
}

/// Whether a mouse button is down now, wherever the pointer is.
///
/// SAFETY: On the main thread.
unsafe fn buttons_held() -> bool {
    // SAFETY: as the caller says; a class method that reads the mouse's state.
    let buttons: usize = unsafe { msg_send![class!(NSEvent), pressedMouseButtons] };
    buttons != 0
}

/// Closes `menu` without its animation, as Chromium closes a page's menu
/// (`-[WebMenuRunner cancelSynchronously]`), with Chromium's fix for macOS 14: there the state of a
/// menu closed this way stayed a while, and a menu opened meanwhile raised an exception.
///
/// SAFETY: `menu` is a live menu, on the main thread.
pub(crate) unsafe fn close(menu: id) {
    if menu.is_null() {
        return;
    }
    // SAFETY: as the caller says. The class method is called only where it exists.
    unsafe {
        let _: () = msg_send![menu, cancelTrackingWithoutAnimation];
        if os_major() == 14
            && let Some(windows) = Class::get("NSPopupMenuWindow")
        {
            let purges: BOOL =
                msg_send![windows, respondsToSelector: sel!(disableWindowReusePurgingCache)];
            if purges == YES {
                let _: () = msg_send![windows, disableWindowReusePurgingCache];
            }
        }
    }
}

/// `NSOperatingSystemVersion`, as AppKit lays it out; only the major version is read.
#[repr(C)]
#[allow(dead_code)]
struct SystemVersion {
    major: isize,
    minor: isize,
    patch: isize,
}

/// The major version of macOS: 14 for Sonoma.
fn os_major() -> isize {
    // SAFETY: A property of the process's info, which returns the version by value.
    let version: SystemVersion = unsafe {
        let info: id = msg_send![class!(NSProcessInfo), processInfo];
        msg_send![info, operatingSystemVersion]
    };
    version.major
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Opener, decide};

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn a_menu_opened_just_after_a_programs_input_is_the_programs() {
        assert_eq!(decide(Some(MS(40)), None, false), Opener::Program);
        assert_eq!(decide(Some(MS(2400)), Some(30.0), false), Opener::Program);
        // The person typed in another app meanwhile: Sid saw none of it.
        assert_eq!(decide(Some(MS(900)), Some(5.0), false), Opener::Program);
    }

    #[test]
    fn a_press_of_the_persons_makes_the_menu_theirs() {
        assert_eq!(decide(Some(MS(40)), Some(0.05), false), Opener::Person);
        assert_eq!(decide(Some(MS(40)), None, true), Opener::Person);
        assert_eq!(decide(None, Some(0.2), false), Opener::Person);
    }

    #[test]
    fn a_menu_long_after_any_input_stays() {
        assert_eq!(decide(Some(MS(2600)), None, false), Opener::Unknown);
        assert_eq!(decide(None, None, false), Opener::Unknown);
        assert_eq!(decide(None, Some(3.0), false), Opener::Unknown);
        // A clock read before the event was timed: no press of the person's.
        assert_eq!(decide(None, Some(-0.5), false), Opener::Unknown);
    }

    #[test]
    fn this_macs_version_is_read() {
        assert!(super::os_major() >= 13);
    }
}
