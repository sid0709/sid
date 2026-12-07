//! The vault's private notes in the desktop's keyring (the Secret Service on D-Bus), through
//! `platform_linux`. Items carry the `service` and `account` attributes `secret-tool` used.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use platform_linux::secret_service;

use super::SERVICE;

/// Only the search is made: the note is not read, and a locked keyring stays locked.
pub(super) fn has(account: &str) -> bool {
    secret_service::exists(SERVICE, account).unwrap_or(false)
}

pub(super) fn read(account: &str) -> Option<Vec<u8>> {
    secret_service::load(SERVICE, account).ok().flatten()
}

pub(super) fn save(account: &str, value: &[u8]) -> bool {
    secret_service::store(SERVICE, account, "Sid memory vault", value).is_ok()
}

pub(super) fn delete(account: &str) {
    let _ = secret_service::delete(SERVICE, account);
}
