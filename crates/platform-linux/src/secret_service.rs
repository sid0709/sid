//! The desktop's keyring: the Secret Service (`org.freedesktop.secrets`) over D-Bus, for the
//! keys and passwords that must not sit in Sid's data folder. It replaces calls of the
//! `secret-tool` program, which many systems do not have installed.
//!
//! An item is found by two attributes, `service` and `account`, exactly as `secret-tool store`
//! and `secret-tool lookup service X account Y` used them, so items kept earlier are still
//! found. Items made here also carry libsecret's `xdg:schema` attribute and are stored in the
//! default collection, replacing an item with the same attributes.
//!
//! Each call opens its own connection to the session bus, and a session on the service, then
//! closes both: nothing is kept between calls, and nothing is cached. The secret travels in a
//! `plain` session, as libsecret's own does when it cannot negotiate encryption; the session
//! bus is a socket only this person (and root) can open, and anything that can read it there
//! could ask the unlocked keyring for the same item.
//!
//! A locked keyring is unlocked through the desktop's own prompt, which can take as long as the
//! person needs (up to two minutes here); every other call is limited to 30 seconds. A
//! dismissed or unanswered prompt is [`Error::Locked`]. Secrets never appear in an error.

#[cfg(not(unix))]
use crate::Error;
use crate::Result;

#[cfg(unix)]
mod client;
#[cfg(all(test, unix))]
mod tests;

/// Keeps `secret` under `service` and `account`, with `label` as its name in the person's keyring
/// manager, replacing an earlier item with the same two attributes.
pub fn store(service: &str, account: &str, label: &str, secret: &[u8]) -> Result<()> {
    #[cfg(unix)]
    {
        client::Client::connect()?.store(service, account, label, secret)
    }
    #[cfg(not(unix))]
    {
        let _ = (service, account, label, secret);
        Err(Error::Unsupported)
    }
}

/// The secret kept under `service` and `account`, or `None` when there is no such item.
pub fn load(service: &str, account: &str) -> Result<Option<Vec<u8>>> {
    #[cfg(unix)]
    {
        client::Client::connect()?.load(service, account)
    }
    #[cfg(not(unix))]
    {
        let _ = (service, account);
        Err(Error::Unsupported)
    }
}

/// Whether an item is kept under `service` and `account`. Only the search is made: the secret is
/// not read and a locked keyring is not unlocked.
pub fn exists(service: &str, account: &str) -> Result<bool> {
    #[cfg(unix)]
    {
        client::Client::connect()?.exists(service, account)
    }
    #[cfg(not(unix))]
    {
        let _ = (service, account);
        Err(Error::Unsupported)
    }
}

/// Forgets the item kept under `service` and `account`. An item that is not there is already
/// forgotten.
pub fn delete(service: &str, account: &str) -> Result<()> {
    #[cfg(unix)]
    {
        client::Client::connect()?.delete(service, account)
    }
    #[cfg(not(unix))]
    {
        let _ = (service, account);
        Err(Error::Unsupported)
    }
}

#[cfg(all(test, not(unix)))]
mod unsupported {
    use super::*;

    #[test]
    fn nothing_is_available_without_unix_sockets() {
        assert_eq!(load("a", "b"), Err(Error::Unsupported));
    }
}
