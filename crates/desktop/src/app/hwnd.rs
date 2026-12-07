//! The Windows handle of a window, as the plain number `platform_windows` takes. A window of
//! another system has none, which is an error rather than a crash.

use std::io;

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// The `HWND` of a GPUI window.
pub(crate) fn of(window: &Window) -> io::Result<isize> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| io::Error::other(error.to_string()))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(handle.hwnd.get()),
        _ => Err(io::Error::other("The window has no Windows handle.")),
    }
}
