use std::{ptr, slice};

use windows_sys::Win32::{
    Foundation::{ERROR_NOT_FOUND, GetLastError},
    Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree,
        CredReadW, CredWriteW,
    },
};

fn target(service: &str, account: &str) -> Vec<u16> {
    format!("{service}/{account}")
        .encode_utf16()
        .chain([0])
        .collect()
}

pub(super) fn read(service: &str, account: &str) -> Result<Option<Vec<u8>>, String> {
    let target = target(service, account);
    let mut credential = ptr::null_mut();
    // SAFETY: target is NUL-terminated and the out pointer stays valid for the call.
    if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) } == 0 {
        // SAFETY: reads the calling thread's error immediately after CredReadW.
        let error = unsafe { GetLastError() };
        return if error == ERROR_NOT_FOUND {
            Ok(None)
        } else {
            Err(format!(
                "Credential Manager could not unlock this profile ({error})."
            ))
        };
    }
    if credential.is_null() {
        return Err("Credential Manager returned no key.".into());
    }
    // SAFETY: CredReadW owns the blob until CredFree. Copy it before releasing the allocation.
    let bytes = unsafe {
        let record = &*credential;
        let bytes = if record.CredentialBlobSize == 0 || record.CredentialBlob.is_null() {
            None
        } else {
            Some(
                slice::from_raw_parts(record.CredentialBlob, record.CredentialBlobSize as usize)
                    .to_vec(),
            )
        };
        CredFree(credential.cast());
        bytes
    };
    bytes
        .map(Some)
        .ok_or_else(|| "Credential Manager returned an empty key.".into())
}

pub(super) fn save(service: &str, account: &str, _label: &str, key: &[u8]) -> Result<(), String> {
    let mut target = target(service, account);
    let mut blob = zeroize::Zeroizing::new(key.to_vec());
    let record = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: all pointers in record stay valid for the synchronous call.
    if unsafe { CredWriteW(&record, 0) } != 0 {
        return Ok(());
    }
    // SAFETY: reads the calling thread's error immediately after CredWriteW.
    Err(format!(
        "Credential Manager could not protect this profile ({}).",
        unsafe { GetLastError() }
    ))
}

pub(super) fn delete(service: &str, account: &str) -> Result<(), String> {
    let target = target(service, account);
    // SAFETY: target is NUL-terminated and stays valid for the call.
    if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } != 0 {
        return Ok(());
    }
    // SAFETY: reads the calling thread's error immediately after CredDeleteW.
    let error = unsafe { GetLastError() };
    if error == ERROR_NOT_FOUND {
        Ok(())
    } else {
        Err(format!(
            "Credential Manager could not forget a password ({error})."
        ))
    }
}
