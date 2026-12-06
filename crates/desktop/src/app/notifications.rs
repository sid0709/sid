//! Web notifications shown by the system's notification center, with the site's host under the
//! title so a page cannot pass its text off as another site's or Sid's own.
//!
//! The platform modules under notifications/ do the showing.

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as os;

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
use windows as os;

// Built by tests on every host: it only calls `platform_linux`, which exists everywhere.
#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(target_os = "linux")]
use linux as os;

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
mod other;
#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
use other as os;

/// Shows a site's notification. `group` names notifications that replace each other, as a web
/// notification's tag does; without it each notification stands alone.
pub(crate) fn show(site: &str, title: &str, body: &str, group: Option<&str>) {
    os::show(site, title, body, group);
}
