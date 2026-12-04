use security_framework::passwords::{get_generic_password, set_generic_password};

use super::SERVICE;

pub(super) fn read(account: &str) -> Result<Option<Vec<u8>>, String> {
    match get_generic_password(SERVICE, account) {
        Ok(key) => Ok(Some(key)),
        Err(error) if error.code() == -25300 => Ok(None),
        Err(error) => Err(format!("Keychain could not unlock this profile ({error}).")),
    }
}

pub(super) fn save(account: &str, key: &[u8]) -> Result<(), String> {
    set_generic_password(SERVICE, account, key)
        .map_err(|error| format!("Keychain could not protect this profile ({error})."))
}
