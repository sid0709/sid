//! The Spaces the window server keeps, which AppKit does not tell: which Spaces a window is in,
//! and each screen's Spaces. These are the window server's own calls (`CGS…`, SkyLight's), looked
//! up at run time: a macOS without one of them gets no Space check, said once, and nothing else
//! changes.
//!
//! A window AppKit shows and that is in no Space is drawn on no screen: on 2026-12-20 the window
//! server took Sid's browser window and its page out of their Space as a page's native menu opened,
//! and they stayed out of sight with Sid still running (docs/diagnostics.md).

use std::{
    ffi::{CStr, c_char, c_void},
    sync::OnceLock,
};

use cocoa::{
    base::{id, nil},
    foundation::{NSAutoreleasePool, NSString},
};
use objc::{class, msg_send, sel, sel_impl};

type Connection = unsafe extern "C" fn() -> i32;
type SpacesOfWindows = unsafe extern "C" fn(i32, i32, id) -> id;
type DisplaySpaces = unsafe extern "C" fn(i32) -> id;

struct Calls {
    connection: Connection,
    spaces_of_windows: SpacesOfWindows,
    display_spaces: Option<DisplaySpaces>,
}

/// `kCGSAllSpacesMask`: the Spaces in front and the others, the person's own and the system's.
const ALL_SPACES: i32 = 7;
/// `RTLD_DEFAULT`: every image loaded in the process. SkyLight comes with AppKit.
const EVERY_IMAGE: *mut c_void = -2isize as *mut c_void;

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

fn calls() -> Option<&'static Calls> {
    static CALLS: OnceLock<Option<Calls>> = OnceLock::new();
    CALLS
        .get_or_init(|| {
            let symbol = |name: &CStr| {
                // SAFETY: A lookup by name in the images loaded; nothing is called.
                let found = unsafe { dlsym(EVERY_IMAGE, name.as_ptr()) };
                (!found.is_null()).then_some(found)
            };
            let connection = symbol(c"CGSMainConnectionID")?;
            let spaces_of_windows = symbol(c"CGSCopySpacesForWindows")?;
            let display_spaces = symbol(c"CGSCopyManagedDisplaySpaces");
            // SAFETY: These are the window server's functions of these signatures, as the
            // window managers and recorders that read Spaces declare them.
            unsafe {
                Some(Calls {
                    connection: std::mem::transmute::<*mut c_void, Connection>(connection),
                    spaces_of_windows: std::mem::transmute::<*mut c_void, SpacesOfWindows>(
                        spaces_of_windows,
                    ),
                    display_spaces: display_spaces
                        .map(|found| std::mem::transmute::<*mut c_void, DisplaySpaces>(found)),
                })
            }
        })
        .as_ref()
}

/// The Spaces window `number` is in; none when it is in none; `None` when this Mac cannot say.
pub(super) fn of(number: isize) -> Option<Vec<u64>> {
    let calls = calls()?;
    // SAFETY: The window server's call with an array it reads and a list it copies for the caller,
    // released here; the rest is autoreleased into the pool drained here.
    unsafe {
        let pool = NSAutoreleasePool::new(nil);
        let window: id = msg_send![class!(NSNumber), numberWithLongLong: number as i64];
        let windows: id = msg_send![class!(NSArray), arrayWithObject: window];
        let found = (calls.spaces_of_windows)((calls.connection)(), ALL_SPACES, windows);
        let spaces = numbers(found);
        if !found.is_null() {
            let _: () = msg_send![found, release];
        }
        pool.drain();
        Some(spaces)
    }
}

/// Each screen with its Space in front and all its Spaces, one line each:
/// `screen 37D8832A: Space 4 in front, Spaces 4, 5`.
pub(super) fn screens() -> Vec<String> {
    let Some(calls) = calls() else {
        return vec!["screens: this Mac does not say which Spaces windows are in".to_owned()];
    };
    let Some(display_spaces) = calls.display_spaces else {
        return Vec::new();
    };
    let mut lines = Vec::new();
    // SAFETY: The window server copies the list for the caller; it is released here. Its
    // dictionaries and their values are read with the keys the window server uses.
    unsafe {
        let pool = NSAutoreleasePool::new(nil);
        let screens = display_spaces((calls.connection)());
        if !screens.is_null() {
            let count: usize = msg_send![screens, count];
            for index in 0..count {
                let screen: id = msg_send![screens, objectAtIndex: index];
                let name = text(value(screen, "Display Identifier"));
                let front = number(value(value(screen, "Current Space"), "ManagedSpaceID"));
                let all: Vec<String> = list(value(screen, "Spaces"))
                    .into_iter()
                    .map(|space| {
                        let kind = number(value(space, "type"));
                        let id = number(value(space, "ManagedSpaceID"));
                        // Type 4 is a window filling the screen in a Space of its own.
                        if kind == 4 {
                            format!("{id} (full screen)")
                        } else {
                            id.to_string()
                        }
                    })
                    .collect();
                lines.push(format!(
                    "screen {}: Space {front} in front, Spaces {}",
                    name.get(..8).unwrap_or(&name),
                    all.join(", ")
                ));
            }
            let _: () = msg_send![screens, release];
        }
        pool.drain();
    }
    lines
}

/// SAFETY: `object` is a dictionary or nil.
unsafe fn value(object: id, key: &str) -> id {
    if object.is_null() {
        return nil;
    }
    // SAFETY: as the caller says; the key is autoreleased into the caller's pool.
    unsafe {
        let key = NSString::alloc(nil).init_str(key).autorelease();
        msg_send![object, objectForKey: key]
    }
}

/// SAFETY: `array` is an array or nil.
unsafe fn list(array: id) -> Vec<id> {
    if array.is_null() {
        return Vec::new();
    }
    // SAFETY: as the caller says.
    unsafe {
        let count: usize = msg_send![array, count];
        (0..count)
            .map(|index| msg_send![array, objectAtIndex: index])
            .collect()
    }
}

/// SAFETY: `array` is an array of numbers or nil.
unsafe fn numbers(array: id) -> Vec<u64> {
    // SAFETY: as the caller says.
    unsafe { list(array).into_iter().map(|item| number(item)).collect() }
}

/// SAFETY: `value` is a number or nil.
unsafe fn number(value: id) -> u64 {
    if value.is_null() {
        return 0;
    }
    // SAFETY: as the caller says.
    unsafe { msg_send![value, unsignedLongLongValue] }
}

/// SAFETY: `value` is a string or nil.
pub(super) unsafe fn text(value: id) -> String {
    if value.is_null() {
        return String::new();
    }
    // SAFETY: as the caller says; the bytes are copied before the string can go.
    unsafe {
        let bytes: *const c_char = msg_send![value, UTF8String];
        if bytes.is_null() {
            return String::new();
        }
        CStr::from_ptr(bytes).to_string_lossy().into_owned()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_window_servers_calls_are_found() {
        // Looked up by name only: no window server is asked anything. A macOS that renames them
        // fails here instead of losing the Space check without a word.
        let calls = super::calls().expect("CGSMainConnectionID and CGSCopySpacesForWindows");
        assert!(
            calls.display_spaces.is_some(),
            "CGSCopyManagedDisplaySpaces"
        );
    }
}
