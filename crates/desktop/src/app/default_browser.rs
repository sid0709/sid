#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
pub(crate) use linux::{is_default, register};
#[cfg(target_os = "macos")]
pub(crate) use mac::is_default;
#[cfg(target_os = "windows")]
pub(crate) use windows::{is_default, register};
