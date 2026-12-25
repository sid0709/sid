//! Windows system integration for Sid: the taskbar jump list and download progress, Windows
//! Hello, Credential Manager, the notification-area icon, toasts, the share UI, shortcuts,
//! default-browser registration, the system's caption buttons over the app's chrome, the windows
//! that stand over it (menus past its edges, the sloth), and those inside it (the pages): their
//! shape, and the shadows that fall on them.
//!
//! Every function exists on every system, so the desktop crate can call them under a small
//! `cfg`. The pure parts (data tables, quoting, models, validation) compile and are tested on any
//! host; the code that calls Windows is `#[cfg(windows)]` and is type-checked from other hosts
//! with `cargo check -p platform-windows --target x86_64-pc-windows-msvc`. On other systems each
//! fallible function returns [`Error::Unsupported`] once its arguments have been validated.
//!
//! Raw window handles cross this API as `isize` (an `HWND`; `0` means none), so callers never
//! depend on the `windows` crate.

mod error;
#[cfg(windows)]
mod native;

pub use error::{Error, Result};

/// The AppUserModelID of Sid's windows: the taskbar groups them under it, and the jump list, the
/// Start Menu shortcut and the registry entries of the installer name the same string.
pub const APP_USER_MODEL_ID: &str = "Sid.Browser";

pub mod app_id;
pub mod caption;
pub mod credentials;
pub mod default_browser;
pub mod download_drag;
pub mod fine_timers;
pub mod hello;
pub mod jump_list;
pub mod outside_press;
pub mod panel;
pub mod popup_menu;
pub mod preferences;
pub mod region;
pub mod shade;
pub mod share;
pub mod shortcut;
pub mod shutdown;
pub mod speech;
pub mod taskbar;
pub mod toast;
pub mod tray;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_app_user_model_id_follows_the_documented_form() {
        // Company.Product, no spaces, at most 128 characters.
        assert!(APP_USER_MODEL_ID.len() <= 128);
        assert!(!APP_USER_MODEL_ID.contains(' '));
        assert_eq!(APP_USER_MODEL_ID.split('.').count(), 2);
    }
}
