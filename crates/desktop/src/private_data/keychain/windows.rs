//! The profile key and the proxy password in Windows Credential Manager, through
//! `platform_windows`. Items are generic credentials named `{service}/{account}` and kept for this
//! computer, as every earlier build stored them.
#![cfg_attr(not(target_os = "windows"), allow(dead_code))]

use platform_windows::credentials;

pub(super) fn read(service: &str, account: &str) -> Result<Option<Vec<u8>>, String> {
    credentials::load(service, account)
        .map_err(|error| format!("Credential Manager could not unlock this profile. {error}"))
}

pub(super) fn save(service: &str, account: &str, _label: &str, key: &[u8]) -> Result<(), String> {
    credentials::store(service, account, key)
        .map_err(|error| format!("Credential Manager could not protect this profile. {error}"))
}

pub(super) fn delete(service: &str, account: &str) -> Result<(), String> {
    credentials::delete(service, account)
        .map_err(|error| format!("Credential Manager could not forget a password. {error}"))
}
