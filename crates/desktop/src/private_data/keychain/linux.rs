//! The profile key and the proxy password in the desktop's keyring: the Secret Service on D-Bus
//! (GNOME Keyring, KWallet's Secret Service, KeePassXC), reached through `platform_linux`. No
//! `secret-tool` program is needed. Items are found by the `service` and `account` attributes
//! `secret-tool` used, so keys that an earlier build stored are still found.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use platform_linux::{Error, secret_service};

pub(super) fn read(service: &str, account: &str) -> Result<Option<Vec<u8>>, String> {
    secret_service::load(service, account)
        .map_err(|error| explain(&error, "could not unlock this profile"))
}

pub(super) fn save(service: &str, account: &str, label: &str, key: &[u8]) -> Result<(), String> {
    secret_service::store(service, account, label, key)
        .map_err(|error| explain(&error, "could not store this key"))
}

pub(super) fn delete(service: &str, account: &str) -> Result<(), String> {
    secret_service::delete(service, account)
        .map_err(|error| explain(&error, "could not forget a password"))
}

/// What to tell the person when the keyring failed: a missing or locked keyring has something
/// they can do, anything else says what the desktop answered.
fn explain(error: &Error, failure: &str) -> String {
    match error {
        Error::Unavailable(_) => format!(
            "Sid keeps its keys in your desktop’s keyring (GNOME Keyring, KWallet or KeePassXC), and none is running. Start one and try again. ({error})"
        ),
        Error::Locked(_) => {
            "Your desktop’s keyring is locked. Unlock it, then try again.".to_owned()
        }
        other => format!("The desktop’s Secret Service {failure}. {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_keyring_says_what_to_start() {
        let text = explain(
            &Error::Unavailable("The desktop service for Secret.Service is not running.".into()),
            "could not unlock this profile",
        );
        assert!(text.contains("keyring"), "{text}");
        assert!(text.contains("Start one"), "{text}");
        assert!(text.ends_with("is not running.)"), "{text}");
    }

    #[test]
    fn a_locked_keyring_says_to_unlock_it() {
        let text = explain(
            &Error::Locked("dismissed".into()),
            "could not store this key",
        );
        assert_eq!(
            text,
            "Your desktop’s keyring is locked. Unlock it, then try again."
        );
    }

    #[test]
    fn another_failure_names_what_was_attempted() {
        let text = explain(
            &Error::Io("broken pipe".into()),
            "could not forget a password",
        );
        assert_eq!(
            text,
            "The desktop’s Secret Service could not forget a password. broken pipe"
        );
    }
}
