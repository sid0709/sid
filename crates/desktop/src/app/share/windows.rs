//! The Windows share UI: `IDataTransferManagerInterop` shows the system's share panel for the page
//! (Nearby sharing, Mail, the apps that take links), through `platform_windows::share`.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use std::io;

use gpui::{App, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// Opens the panel over the window. It runs on the window's own thread, which Windows asks for.
pub(super) fn show(
    window: &mut Window,
    title: &str,
    address: &str,
    _cx: &mut App,
) -> io::Result<()> {
    let handle = hwnd(&*window)?;
    platform_windows::share::show(handle, title, address).map_err(io::Error::from)
}

/// The `HWND` of a window, the number `platform_windows` takes.
pub(crate) fn hwnd(window: &Window) -> io::Result<isize> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| io::Error::other(error.to_string()))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(handle) => Ok(handle.hwnd.get()),
        _ => Err(io::Error::other("The window has no Windows handle.")),
    }
}
