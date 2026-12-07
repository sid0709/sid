//! The vault's private notes in Windows Credential Manager, through `platform_windows`.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use platform_windows::credentials;

use super::SERVICE;

/// Credential Manager gives no way to ask without reading.
pub(super) fn has(account: &str) -> bool {
    read(account).is_some()
}

/// A note that was stored empty reads as nothing, as it always has.
pub(super) fn read(account: &str) -> Option<Vec<u8>> {
    credentials::load(SERVICE, account)
        .ok()
        .flatten()
        .filter(|value| !value.is_empty())
}

/// Credential Manager keeps at most 2,560 bytes in one item, so a longer value is not kept.
pub(super) fn save(account: &str, value: &[u8]) -> bool {
    credentials::store(SERVICE, account, value).is_ok()
}

pub(super) fn delete(account: &str) {
    let _ = credentials::delete(SERVICE, account);
}
