//! Helpers shared by the Windows implementations. Compiled on Windows only.

use std::{ffi::c_void, mem::ManuallyDrop, ptr};

use windows::{
    Win32::{
        Foundation::{E_FAIL, E_OUTOFMEMORY, HWND, LPARAM},
        System::{
            Com::{
                COINIT, CoInitializeEx, CoTaskMemAlloc, CoUninitialize,
                StructuredStorage::{
                    PROPVARIANT, PROPVARIANT_0, PROPVARIANT_0_0, PROPVARIANT_0_0_0,
                },
            },
            Threading::GetCurrentProcessId,
            Variant::VT_LPWSTR,
        },
        UI::WindowsAndMessaging::{
            EnumWindows, GW_OWNER, GetForegroundWindow, GetWindow, GetWindowThreadProcessId,
            IsWindowVisible,
        },
    },
    core::{BOOL, PCWSTR, PWSTR},
};

use crate::Error;

/// UTF-16 with the terminating NUL that Windows APIs expect.
pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// A pointer to NUL-terminated UTF-16 text; `text` must outlive every use of it.
pub(crate) fn pcwstr(text: &[u16]) -> PCWSTR {
    PCWSTR(text.as_ptr())
}

/// A Windows call that failed, as this crate's error.
pub(crate) fn os(call: &'static str, error: &windows::core::Error) -> Error {
    Error::Os {
        call,
        code: error.code().0,
    }
}

/// The calling thread's last Win32 error, for calls that answer only success or failure. A call
/// that failed without setting one is reported as `E_FAIL`.
pub(crate) fn last_error(call: &'static str) -> Error {
    let error = windows::core::Error::from_win32();
    let code = if error.code().0 == 0 {
        E_FAIL.0
    } else {
        error.code().0
    };
    Error::Os { call, code }
}

/// A window handle as the raw number callers hand over.
pub(crate) fn hwnd(window: isize) -> HWND {
    HWND(window as *mut c_void)
}

/// COM initialised on the calling thread for as long as the value lives. A thread that already
/// has COM in another mode keeps it, and is left alone when this goes.
pub(crate) struct Com {
    initialized: bool,
}

impl Com {
    pub(crate) fn init(model: COINIT) -> Self {
        // SAFETY: CoInitializeEx has no preconditions; a thread that already has another model
        // answers RPC_E_CHANGED_MODE, which is not a success, so it is not balanced below.
        let result = unsafe { CoInitializeEx(None, model) };
        Self {
            initialized: result.is_ok(),
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: balances the successful CoInitializeEx of `init` on this same thread.
            unsafe { CoUninitialize() };
        }
    }
}

/// Initialises COM on this thread once and keeps it for the thread's life, for objects (event
/// handlers, windows) that must outlive the call that made them.
pub(crate) fn keep_com(model: COINIT) {
    thread_local! {
        static KEPT: std::cell::RefCell<Option<Com>> = const { std::cell::RefCell::new(None) };
    }
    KEPT.with_borrow_mut(|kept| {
        if kept.is_none() {
            *kept = Some(Com::init(model));
        }
    });
}

/// A `VT_LPWSTR` property value, the type the shell's string properties (System.Title,
/// System.AppUserModel.ID) are stored as. The text is copied into COM memory that
/// `PropVariantClear` frees when the value is dropped.
pub(crate) fn string_variant(text: &str) -> windows::core::Result<PROPVARIANT> {
    let text = wide(text);
    let bytes = text.len() * size_of::<u16>();
    // SAFETY: CoTaskMemAlloc has no preconditions; the block is owned by the PROPVARIANT below.
    let memory = unsafe { CoTaskMemAlloc(bytes) }.cast::<u16>();
    if memory.is_null() {
        return Err(E_OUTOFMEMORY.into());
    }
    // SAFETY: `memory` holds `text.len()` u16 values and cannot overlap a Rust vector.
    unsafe { ptr::copy_nonoverlapping(text.as_ptr(), memory, text.len()) };
    Ok(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_LPWSTR,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: PROPVARIANT_0_0_0 {
                    pwszVal: PWSTR(memory),
                },
            }),
        },
    })
}

/// `window` when it names a window; otherwise the foreground window if this process owns it, or
/// else the first visible top-level window of this process.
pub(crate) fn window_of_this_process(window: isize) -> Option<HWND> {
    if window != 0 {
        return Some(hwnd(window));
    }
    // SAFETY: these calls take no pointers other than the out-parameters passed below.
    unsafe {
        let own = GetCurrentProcessId();
        let foreground = GetForegroundWindow();
        if !foreground.is_invalid() && process_of(foreground) == own {
            return Some(foreground);
        }
        let mut found = ptr::null_mut::<c_void>();
        // The callback only writes through the pointer, and EnumWindows is synchronous.
        let _ = EnumWindows(Some(first_window), LPARAM(&raw mut found as isize));
        (!found.is_null()).then_some(HWND(found))
    }
}

/// The process that owns a window.
///
/// # Safety
/// `window` may be any handle value; Windows answers 0 for one that is not a window.
unsafe fn process_of(window: HWND) -> u32 {
    let mut process = 0_u32;
    // SAFETY: the out-pointer is a valid local.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

/// `EnumWindows` callback: records the first visible, unowned window of this process in the
/// `*mut c_void` that `parameter` points to, and stops.
unsafe extern "system" fn first_window(window: HWND, parameter: LPARAM) -> BOOL {
    // SAFETY: the process id lookup accepts any handle.
    let ours = unsafe { process_of(window) == GetCurrentProcessId() };
    // SAFETY: IsWindowVisible and GetWindow accept any handle.
    let top_level =
        unsafe { IsWindowVisible(window).as_bool() && GetWindow(window, GW_OWNER).is_err() };
    if ours && top_level {
        // SAFETY: `parameter` is the address of the local `found` in `window_of_this_process`,
        // which is alive for the whole synchronous EnumWindows call.
        unsafe { *(parameter.0 as *mut *mut c_void) = window.0 };
        return BOOL(0);
    }
    BOOL(1)
}

/// Windows for tests: they are never shown.
#[cfg(test)]
pub(crate) mod testing {
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, WINDOW_STYLE, WS_CHILD, WS_POPUP, WS_VISIBLE,
    };
    use windows::core::w;

    use super::{HWND, hwnd};

    /// A window that is not shown, gone with the value, and its children with it.
    pub(crate) struct Hidden(HWND);

    impl Hidden {
        pub(crate) fn window() -> Self {
            Self(create(WS_POPUP, [0, 0, 400, 300], None))
        }

        pub(crate) fn handle(&self) -> isize {
            self.0.0 as isize
        }

        /// A window inside this one, which would be seen if this one were.
        pub(crate) fn child(&self, edges: [i32; 4]) -> isize {
            create(WS_CHILD | WS_VISIBLE, edges, Some(self.0)).0 as isize
        }
    }

    impl Drop for Hidden {
        fn drop(&mut self) {
            // SAFETY: the window was made on this thread, which is the one that ends it.
            let _ = unsafe { DestroyWindow(hwnd(self.handle())) };
        }
    }

    fn create(style: WINDOW_STYLE, edges: [i32; 4], parent: Option<HWND>) -> HWND {
        let [left, top, right, bottom] = edges;
        // SAFETY: "Static" is a class of the system's, and the names are constants.
        unsafe {
            CreateWindowExW(
                Default::default(),
                w!("Static"),
                w!(""),
                style,
                left,
                top,
                right - left,
                bottom - top,
                parent,
                None,
                None,
                None,
            )
        }
        .expect("a window")
    }
}
