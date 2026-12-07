//! Windows Credential Manager: small secrets kept for the signed-in user.
//!
//! Items are generic credentials named `{service}/{account}` and persisted for this computer, the
//! way Sid has always stored them, so what an earlier build saved is still found.

use crate::{Error, Result};

/// The most bytes Credential Manager keeps in one item (`CRED_MAX_CREDENTIAL_BLOB_SIZE`).
pub const MAX_SECRET_BYTES: usize = 2560;

/// The longest target name of a generic credential, in UTF-16 units
/// (`CRED_MAX_GENERIC_TARGET_NAME_LENGTH`).
const MAX_TARGET_UNITS: usize = 32767;

/// The name an item is kept under.
pub fn target_name(service: &str, account: &str) -> String {
    format!("{service}/{account}")
}

fn check_target(service: &str, account: &str) -> Result<String> {
    let target = target_name(service, account);
    if service.is_empty() || account.is_empty() {
        return Err(Error::invalid(
            "A stored secret needs a service and an account name.",
        ));
    }
    if target.contains('\0') || target.encode_utf16().count() > MAX_TARGET_UNITS {
        return Err(Error::invalid("The name of a stored secret is not valid."));
    }
    Ok(target)
}

/// Keeps `secret` under the service and account, replacing what was there. Fails with
/// [`Error::Invalid`] when it is longer than [`MAX_SECRET_BYTES`].
pub fn store(service: &str, account: &str, secret: &[u8]) -> Result<()> {
    let target = check_store(service, account, secret)?;
    imp::store(&target, secret)
}

/// The target name of an item that may be stored, or why it may not.
fn check_store(service: &str, account: &str, secret: &[u8]) -> Result<String> {
    if secret.len() > MAX_SECRET_BYTES {
        return Err(Error::invalid(format!(
            "Credential Manager keeps at most {MAX_SECRET_BYTES} bytes in one item."
        )));
    }
    check_target(service, account)
}

/// What is kept under the service and account: `None` when there is nothing, and possibly an
/// empty value when an empty secret was stored.
pub fn load(service: &str, account: &str) -> Result<Option<Vec<u8>>> {
    let target = check_target(service, account)?;
    imp::load(&target)
}

/// Forgets what is kept under the service and account; nothing kept is not an error.
pub fn delete(service: &str, account: &str) -> Result<()> {
    let target = check_target(service, account)?;
    imp::delete(&target)
}

#[cfg(windows)]
mod imp {
    use std::{ptr, slice};

    use windows::Win32::{
        Foundation::ERROR_NOT_FOUND,
        Security::Credentials::{
            CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
            CredReadW, CredWriteW,
        },
    };
    use windows::core::PWSTR;

    use crate::{Error, Result, native};

    /// A credential record owned by Credential Manager, freed with `CredFree`.
    struct Record(*mut CREDENTIALW);

    impl Drop for Record {
        fn drop(&mut self) {
            // SAFETY: the pointer came from a successful CredReadW and is freed once.
            unsafe { CredFree(self.0.cast()) };
        }
    }

    pub(super) fn store(target: &str, secret: &[u8]) -> Result<()> {
        let mut name = native::wide(target);
        let record = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: PWSTR(name.as_mut_ptr()),
            CredentialBlobSize: secret.len() as u32,
            // CredWriteW only reads the blob; the field is a mutable pointer for the read API.
            CredentialBlob: secret.as_ptr().cast_mut(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: every pointer in `record` stays valid for the synchronous call, and the blob is
        // not written through.
        unsafe { CredWriteW(&record, 0) }.map_err(|error| native::os("CredWriteW", &error))
    }

    pub(super) fn load(target: &str) -> Result<Option<Vec<u8>>> {
        let name = native::wide(target);
        let mut found: *mut CREDENTIALW = ptr::null_mut();
        // SAFETY: `name` is NUL-terminated and the out pointer is a valid local.
        let read = unsafe { CredReadW(native::pcwstr(&name), CRED_TYPE_GENERIC, None, &mut found) };
        match read {
            Ok(()) => {}
            Err(error) if error.code() == ERROR_NOT_FOUND.to_hresult() => return Ok(None),
            Err(error) => return Err(native::os("CredReadW", &error)),
        }
        if found.is_null() {
            return Err(Error::invalid("Credential Manager returned no item."));
        }
        let record = Record(found);
        // SAFETY: CredReadW owns the item until `record` is dropped; the blob is copied first.
        let value = unsafe {
            let item = &*record.0;
            if item.CredentialBlobSize == 0 || item.CredentialBlob.is_null() {
                Vec::new()
            } else {
                slice::from_raw_parts(item.CredentialBlob, item.CredentialBlobSize as usize)
                    .to_vec()
            }
        };
        Ok(Some(value))
    }

    pub(super) fn delete(target: &str) -> Result<()> {
        let name = native::wide(target);
        // SAFETY: `name` is NUL-terminated and outlives the call.
        match unsafe { CredDeleteW(native::pcwstr(&name), CRED_TYPE_GENERIC, None) } {
            Ok(()) => Ok(()),
            Err(error) if error.code() == ERROR_NOT_FOUND.to_hresult() => Ok(()),
            Err(error) => Err(native::os("CredDeleteW", &error)),
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use crate::{Error, Result};

    pub(super) fn store(_target: &str, _secret: &[u8]) -> Result<()> {
        Err(Error::Unsupported)
    }

    pub(super) fn load(_target: &str) -> Result<Option<Vec<u8>>> {
        Err(Error::Unsupported)
    }

    pub(super) fn delete(_target: &str) -> Result<()> {
        Err(Error::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_target_name_is_service_slash_account() {
        assert_eq!(
            target_name("org.sid.browser.private-data", "abc:1"),
            "org.sid.browser.private-data/abc:1"
        );
    }

    #[test]
    fn a_secret_over_the_limit_is_refused_before_windows_is_asked() {
        let at_limit = vec![7_u8; MAX_SECRET_BYTES];
        assert_eq!(
            check_store("service", "account", &at_limit),
            Ok("service/account".to_owned())
        );
        let over = vec![7_u8; MAX_SECRET_BYTES + 1];
        match check_store("service", "account", &over) {
            Err(Error::Invalid(text)) => assert!(text.contains("2560")),
            other => panic!("expected an invalid-argument error, got {other:?}"),
        }
        match store("service", "account", &over) {
            Err(Error::Invalid(_)) => {}
            other => panic!("expected an invalid-argument error, got {other:?}"),
        }
    }

    #[test]
    fn names_that_windows_would_refuse_are_invalid() {
        assert!(matches!(load("", "a"), Err(Error::Invalid(_))));
        assert!(matches!(load("s", ""), Err(Error::Invalid(_))));
        assert!(matches!(delete("s", "a\0b"), Err(Error::Invalid(_))));
        let long = "x".repeat(MAX_TARGET_UNITS);
        assert!(matches!(load("s", &long), Err(Error::Invalid(_))));
    }

    #[cfg(not(windows))]
    #[test]
    fn other_systems_are_unsupported() {
        assert_eq!(store("s", "a", b"x"), Err(Error::Unsupported));
        assert_eq!(load("s", "a"), Err(Error::Unsupported));
        assert_eq!(delete("s", "a"), Err(Error::Unsupported));
    }
}
