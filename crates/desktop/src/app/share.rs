//! Sharing a web page through the system's own share UI.
//!
//! The platform modules under share/ open it: the macOS share sheet and the Windows share UI.
//! Linux has no system share sheet, so it offers to copy the link or to send it by mail.

use std::io;

use gpui::{App, Window};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as os;

// Built by tests on every host: these only call `platform_windows` and `platform_linux`, which
// exist everywhere, so the Mac type-checks them too.
#[cfg(any(target_os = "windows", test))]
mod windows;
#[cfg(target_os = "windows")]
use windows as os;

#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod other;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
use other as os;

/// Opens the share UI for a web address, anchored to the window. `title` is the page's title,
/// for the systems whose share UI shows one.
pub(crate) fn show(
    window: &mut Window,
    title: &str,
    address: &str,
    cx: &mut App,
) -> io::Result<()> {
    os::show(window, title, address, cx)
}
