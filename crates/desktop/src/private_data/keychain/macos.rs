use security_framework::passwords::{
    delete_generic_password, get_generic_password, set_generic_password,
};

/// The Keychain's "no such item".
const NOT_FOUND: i32 = -25300;

pub(super) fn read(service: &str, account: &str) -> Result<Option<Vec<u8>>, String> {
    match get_generic_password(service, account) {
        Ok(secret) => Ok(Some(secret)),
        Err(error) if error.code() == NOT_FOUND => Ok(None),
        Err(error) => Err(format!("Keychain could not unlock this profile ({error}).")),
    }
}

pub(super) fn save(
    service: &str,
    account: &str,
    _label: &str,
    secret: &[u8],
) -> Result<(), String> {
    set_generic_password(service, account, secret)
        .map_err(|error| format!("Keychain could not protect this profile ({error})."))
}

pub(super) fn delete(service: &str, account: &str) -> Result<(), String> {
    match delete_generic_password(service, account) {
        Ok(()) => Ok(()),
        Err(error) if error.code() == NOT_FOUND => Ok(()),
        Err(error) => Err(format!("Keychain could not forget a password ({error}).")),
    }
}
