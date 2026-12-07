//! The Windows share UI: `IDataTransferManagerInterop` shows the system's share panel for the page
//! (Nearby sharing, Mail, the apps that take links), through `platform_windows::share`.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use std::io;

use gpui::{App, Window};

/// Opens the panel over the window. It runs on the window's own thread, which Windows asks for.
pub(super) fn show(
    window: &mut Window,
    title: &str,
    address: &str,
    _cx: &mut App,
) -> io::Result<()> {
    let handle = crate::app::hwnd::of(window)?;
    platform_windows::share::show(handle, title, address).map_err(io::Error::from)
}
