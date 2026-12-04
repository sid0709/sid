//! Sharing a web page through the system's own share UI.
//!
//! The platform modules under share/ open it: the macOS share sheet, and the Windows share UI
//! once built. Linux has no system share sheet, so it hands the link to the mail client.

use std::io;

use gpui::Window;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as os;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as os;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod other;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
use other as os;

/// Opens the share UI for a web address, anchored to the window.
pub(crate) fn show(window: &Window, address: &str) -> io::Result<()> {
    os::show(window, address)
}
