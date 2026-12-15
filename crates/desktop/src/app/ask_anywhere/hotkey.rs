//! The keys that ask Sid from any app, as a hot key of the whole system: Carbon's
//! `RegisterEventHotKey`, which needs no permission of the person (unlike watching every key with
//! an event tap). The system tells Sid when the keys are pressed, whichever app is in front; the
//! handler only notes it, and the app's own loop takes the note (`take_press`).

use std::{
    cell::Cell,
    ffi::c_void,
    ptr::null_mut,
    sync::atomic::{AtomicBool, Ordering},
};

use browser_core::AskAnywhere;

#[repr(C)]
struct EventTypeSpec {
    class: u32,
    kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct EventHotKeyId {
    signature: u32,
    id: u32,
}

type Handler = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: Handler,
        count: u32,
        types: *const EventTypeSpec,
        user: *mut c_void,
        installed: *mut *mut c_void,
    ) -> i32;
    fn RegisterEventHotKey(
        code: u32,
        modifiers: u32,
        id: EventHotKeyId,
        target: *mut c_void,
        options: u32,
        registered: *mut *mut c_void,
    ) -> i32;
    fn UnregisterEventHotKey(registered: *mut c_void) -> i32;
}

/// `kEventClassKeyboard` and `kEventHotKeyPressed`.
const KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
const HOT_KEY_PRESSED: u32 = 5;
/// Sid's mark on its hot key.
const SIGNATURE: u32 = u32::from_be_bytes(*b"SidA");

static PRESSED: AtomicBool = AtomicBool::new(false);

thread_local! {
    static INSTALLED: Cell<bool> = const { Cell::new(false) };
    /// The hot key registered now, as the system keeps it.
    static REGISTERED: Cell<usize> = const { Cell::new(0) };
}

extern "C" fn pressed(_: *mut c_void, _: *mut c_void, _: *mut c_void) -> i32 {
    PRESSED.store(true, Ordering::Relaxed);
    // noErr: the press is Sid's.
    0
}

/// Makes `keys` Sid's hot key, in place of the one before. Returns false when the system refused
/// them, which is what it does when another app holds the same keys. Main thread only.
pub(super) fn register(keys: AskAnywhere) -> bool {
    // SAFETY: Carbon's event calls, on the main thread, with values that live as long as they
    // need: the type list is read during the call, the handler is a plain function.
    unsafe {
        if !INSTALLED.get() {
            let types = [EventTypeSpec {
                class: KEYBOARD,
                kind: HOT_KEY_PRESSED,
            }];
            let status = InstallEventHandler(
                GetApplicationEventTarget(),
                pressed,
                1,
                types.as_ptr(),
                null_mut(),
                null_mut(),
            );
            if status != 0 {
                return false;
            }
            INSTALLED.set(true);
        }
        let before = REGISTERED.replace(0);
        if before != 0 {
            UnregisterEventHotKey(before as *mut c_void);
        }
        let Some((code, modifiers)) = keys.carbon() else {
            return true;
        };
        let mut registered = null_mut();
        let status = RegisterEventHotKey(
            code,
            modifiers,
            EventHotKeyId {
                signature: SIGNATURE,
                id: 1,
            },
            GetApplicationEventTarget(),
            0,
            &mut registered,
        );
        if status != 0 || registered.is_null() {
            return false;
        }
        REGISTERED.set(registered as usize);
        true
    }
}

/// Whether the keys were pressed since the last time this was asked.
pub(super) fn take_press() -> bool {
    PRESSED.swap(false, Ordering::Relaxed)
}
