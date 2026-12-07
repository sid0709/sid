//! Where the words of the vault's private notes are kept: the system's credential store, one item
//! for each note, under an account that names the profile's folder. Every profile has its own, so a
//! private note of the same name in two profiles never shares one item.

// Built by tests on every host, so the Mac type-checks the Linux and Windows modules too.
#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "windows", test))]
mod windows;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use macos as system;
#[cfg(target_os = "windows")]
use windows as system;

use std::path::Path;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use memory_vault::SecretStore;
use ring::digest::{SHA256, digest};
use zeroize::Zeroizing;

const SERVICE: &str = "org.sid.browser.vault";

pub(super) struct Credentials {
    profile: String,
}

impl Credentials {
    /// The credentials of the vault kept in `folder`, which exists.
    pub(super) fn of(folder: &Path) -> Self {
        let name = folder
            .canonicalize()
            .unwrap_or_else(|_| folder.to_path_buf());
        Self {
            profile: URL_SAFE_NO_PAD.encode(digest(&SHA256, name.as_os_str().as_encoded_bytes())),
        }
    }

    fn account(&self, key: &str) -> String {
        format!("{}:{key}", self.profile)
    }
}

impl SecretStore for Credentials {
    fn has(&self, key: &str) -> bool {
        system::has(&self.account(key))
    }

    fn get(&self, key: &str) -> Option<String> {
        let value = Zeroizing::new(system::read(&self.account(key))?);
        std::str::from_utf8(&value).ok().map(str::to_owned)
    }

    fn set(&self, key: &str, value: &str) -> bool {
        system::save(&self.account(key), value.as_bytes())
    }

    fn delete(&self, key: &str) {
        system::delete(&self.account(key));
    }
}
