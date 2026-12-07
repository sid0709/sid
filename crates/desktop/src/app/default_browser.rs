// The Linux and Windows modules call only `platform_linux` and `platform_windows`, which exist on
// every host, so tests build them everywhere and the Mac type-checks them.
#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(any(target_os = "windows", test))]
mod windows;

#[cfg(target_os = "linux")]
pub(crate) use linux::{is_default, register};
#[cfg(target_os = "macos")]
pub(crate) use mac::is_default;
#[cfg(target_os = "windows")]
pub(crate) use windows::{is_default, register};
