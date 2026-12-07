//! Sid as a browser Windows offers in Settings > Apps > Default apps. Windows never lets a program
//! choose the default for its user, so registering only makes Sid appear in the list (the
//! registry entries `platform_windows` writes under `HKEY_CURRENT_USER`, the same as the
//! installer's); the window then opens the page where the person chooses.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use std::{env, io};

use platform_windows::default_browser;

/// Whether the person has chosen Sid for both `http` and `https`.
pub(crate) fn is_default() -> Option<bool> {
    default_browser::is_default().ok()
}

pub(crate) fn register() -> io::Result<()> {
    let exe = env::current_exe()?;
    default_browser::register(&exe).map_err(io::Error::from)
}
