//! Linux system integration for Sid, behind small safe functions.
//!
//! - [`secret_service`]: the desktop's keyring (the Secret Service on D-Bus) for the profile key,
//!   the proxy password and the vault's notes, without a `secret-tool` subprocess.
//! - [`tray`]: a notification-area icon and menu (StatusNotifierItem with a dbusmenu), for
//!   running in the background after the last window closed.
//! - [`default_browser`]: the `.desktop` file, the icons and the `xdg-settings` / `xdg-mime`
//!   calls that make Sid the default browser, and the question whether it is.
//! - [`notifications`]: a website's notification, shown by the desktop's notification server.
//! - [`share`]: the Linux fallback for "Share page": a mail with the link, through `xdg-open`.
//! - [`sandbox`]: whether Sid runs inside Flatpak.
//!
//! Everything is pure Rust: D-Bus goes through `zbus`, which needs no C library, so the crate
//! type-checks from any Unix host and its D-Bus logic is tested over a private socket pair
//! instead of a session bus. On a system that is not Unix every fallible function returns
//! [`Error::Unsupported`], so the desktop crate can call them without `cfg` at each call site.

// Without Unix sockets the D-Bus code is not built, so the pure helpers made for it are unused.
#![cfg_attr(not(unix), allow(dead_code))]

mod error;
pub use error::{Error, Result};

#[cfg(unix)]
mod dbus;

pub mod default_browser;
pub mod notifications;
pub mod sandbox;
pub mod secret_service;
pub mod share;
pub mod tray;

/// The application id: the Flatpak and AppStream id, the Wayland `app_id` and the X11 class.
pub const APP_ID: &str = "org.sid.browser";
/// The desktop file's id, which `xdg-settings` and `xdg-mime` name Sid by.
pub const DESKTOP_ID: &str = "org.sid.browser.desktop";
