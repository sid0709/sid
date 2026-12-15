//! Chrome on this computer, brought along when sync turns on, as Chrome's own sign-in brings an
//! account's data. Google keeps Chrome Sync's servers to Google Chrome, so what Chrome holds comes
//! from its profile folder here: the profile signed in to the same Google account (else the one
//! Chrome used last), with its bookmarks, history, Chrome Web Store extensions and saved
//! passwords. Sid's own encrypted sync then carries them to the person's other devices.

mod extensions;
#[cfg(target_os = "macos")]
mod passwords;
mod profile;

use std::path::{Path, PathBuf};

use browser_core::{Bookmark, Link};

pub(crate) use extensions::Extension;

use crate::private_data::Login;

/// What was read from Chrome.
#[derive(Default)]
pub(crate) struct Brought {
    pub(crate) bookmarks: Vec<Bookmark>,
    pub(crate) history: Vec<Link>,
    /// Chrome Web Store extensions the person installed and kept on.
    pub(crate) extensions: Vec<Extension>,
    /// Saved sign-ins, already left out when the vault has the same site and username.
    pub(crate) logins: Vec<Login>,
    pub(crate) errors: Vec<String>,
}

/// Chrome's data folder on this computer.
fn root() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return dirs::home_dir().map(|home| home.join("Library/Application Support/Google/Chrome"));
    #[cfg(target_os = "windows")]
    return dirs::data_local_dir().map(|local| local.join("Google/Chrome/User Data"));
    #[cfg(target_os = "linux")]
    return dirs::config_dir().map(|config| config.join("google-chrome"));
    #[allow(unreachable_code)]
    None
}

/// What looking for Chrome on this computer found.
pub(crate) enum Found {
    /// No Chrome here, or no profile of it.
    Missing,
    /// Chrome is here, but macOS keeps its data from Sid (Privacy & Security protects other apps'
    /// data) until Sid has Full Disk Access.
    Blocked,
    Read(Brought),
}

/// Reads Chrome's profile for the Google account `email`. `saved` are the vault's sign-ins as
/// (site, username), so that only new ones are read; `None` leaves passwords out.
pub(crate) fn read(email: Option<&str>, saved: Option<&[(String, String)]>) -> Found {
    let Some(root) = root() else {
        return Found::Missing;
    };
    if blocked(&root) {
        return Found::Blocked;
    }
    read_from(&root, email, saved).map_or(Found::Missing, Found::Read)
}

/// Whether Chrome's folder is here but may not be opened: its own entry can be looked at, what is
/// in it cannot.
fn blocked(root: &Path) -> bool {
    let refused = |result: std::io::Result<()>| {
        result.is_err_and(|error| error.kind() == std::io::ErrorKind::PermissionDenied)
    };
    refused(std::fs::metadata(root).map(drop))
        || root.is_dir()
            && (refused(std::fs::read_dir(root).map(drop))
                || refused(std::fs::File::open(root.join("Local State")).map(drop)))
}

fn read_from(
    root: &Path,
    email: Option<&str>,
    saved: Option<&[(String, String)]>,
) -> Option<Brought> {
    let state = crate::profile_picker::import::sources::open_json(&root.join("Local State"))
        .unwrap_or_default();
    let folder = profile::choose(&state, email, |name| root.join(name).is_dir())?;
    let folder = root.join(folder);
    let mut brought = Brought::default();
    if let Some(source) =
        crate::profile_picker::import::sources::chromium_profile("Chrome", folder.clone())
    {
        let imported = source.read(true, true);
        brought.bookmarks = imported.bookmarks;
        brought.history = imported.history;
        brought.errors = imported.errors;
    }
    // Bookmarks saved to the Google account rather than to this computer: Chrome keeps them in
    // `AccountBookmarks` (signed in to Chrome, as Chrome now signs in without turning sync on),
    // and earlier builds named the file `Account Bookmarks`.
    for name in ["AccountBookmarks", "Account Bookmarks"] {
        let account_bookmarks = folder.join(name);
        if !account_bookmarks.is_file() {
            continue;
        }
        let source = crate::profile_picker::import::sources::Source::from_file(account_bookmarks);
        let imported = source.read(true, false);
        brought.bookmarks.extend(imported.bookmarks);
        brought.errors.extend(imported.errors);
    }
    brought.extensions = extensions::installed(&folder);
    #[cfg(target_os = "macos")]
    if let Some(saved) = saved {
        match passwords::read(&folder, saved) {
            Ok(logins) => brought.logins = logins,
            Err(error) => brought.errors.push(format!("Passwords: {error}")),
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = saved;
    Some(brought)
}

#[cfg(test)]
mod tests;
