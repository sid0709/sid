use std::io;

use raw_window_handle::{RawWindowHandle, WindowHandle};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetWindowDisplayAffinity, SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE,
};

#[derive(Default)]
pub struct CapturePolicy {
    previous: Option<u32>,
}

impl CapturePolicy {
    pub fn apply(&mut self, handle: WindowHandle<'_>, exclude: bool) -> io::Result<()> {
        if !exclude && self.previous.is_none() {
            return Ok(());
        }
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return Err(io::Error::other("The window has no Win32 handle."));
        };
        self.apply_hwnd(
            handle.hwnd.get() as windows_sys::Win32::Foundation::HWND,
            exclude,
        )
    }

    pub(crate) fn apply_cef(&mut self, window: &cef::Window, exclude: bool) -> io::Result<()> {
        use cef::ImplWindow as _;
        // CEF's `HWND` is a struct around the raw pointer.
        let hwnd: windows_sys::Win32::Foundation::HWND = window.window_handle().0.cast();
        if hwnd.is_null() {
            return Err(io::Error::other(
                "The extensions window has no Win32 handle.",
            ));
        }
        self.apply_hwnd(hwnd, exclude)
    }

    fn apply_hwnd(
        &mut self,
        hwnd: windows_sys::Win32::Foundation::HWND,
        exclude: bool,
    ) -> io::Result<()> {
        let mut current = 0;
        // SAFETY: The caller holds the live window until this call returns.
        // GetWindowDisplayAffinity writes to the supplied stack DWORD.
        if unsafe { GetWindowDisplayAffinity(hwnd, &mut current) } == 0 {
            return Err(io::Error::last_os_error());
        }

        if exclude && current == WDA_EXCLUDEFROMCAPTURE {
            return Ok(());
        }
        if !exclude && current != WDA_EXCLUDEFROMCAPTURE {
            self.previous = None;
            return Ok(());
        }

        let value = if exclude {
            WDA_EXCLUDEFROMCAPTURE
        } else {
            self.previous.unwrap_or_default()
        };
        // SAFETY: hwnd is the top-level window's live handle in this process.
        if unsafe { SetWindowDisplayAffinity(hwnd, value) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if exclude {
            self.previous.get_or_insert(current);
        } else {
            self.previous = None;
        }
        Ok(())
    }
}
