use security_framework::{
    item::{ItemClass, ItemSearchOptions},
    passwords::{delete_generic_password, get_generic_password, set_generic_password},
};

use super::SERVICE;

/// Whether there is an item, without reading its value (reading may ask for the Mac's password).
pub(super) fn has(account: &str) -> bool {
    ItemSearchOptions::new()
        .class(ItemClass::generic_password())
        .service(SERVICE)
        .account(account)
        .load_attributes(true)
        .search()
        .is_ok_and(|found| !found.is_empty())
}

pub(super) fn read(account: &str) -> Option<Vec<u8>> {
    get_generic_password(SERVICE, account).ok()
}

pub(super) fn save(account: &str, value: &[u8]) -> bool {
    set_generic_password(SERVICE, account, value)
        .inspect_err(|error| eprintln!("Sid: the Keychain would not keep a vault value: {error}"))
        .is_ok()
}

pub(super) fn delete(account: &str) {
    // An item that is not there is already deleted.
    if let Err(error) = delete_generic_password(SERVICE, account)
        && error.code() != -25300
    {
        eprintln!("Sid: the Keychain would not delete a vault value: {error}");
    }
}
