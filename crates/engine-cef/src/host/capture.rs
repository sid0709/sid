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
        let hwnd = handle.hwnd.get() as windows_sys::Win32::Foundation::HWND;
        let mut current = 0;
        // SAFETY: The live GPUI window lends its HWND until this call returns.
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
