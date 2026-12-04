use std::{ptr, slice};

use windows_sys::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW,
    CredWriteW,
};

use super::SERVICE;

fn target(account: &str) -> Vec<u16> {
    format!("{SERVICE}/{account}")
        .encode_utf16()
        .chain([0])
        .collect()
}

/// Credential Manager gives no way to ask without reading.
pub(super) fn has(account: &str) -> bool {
    read(account).is_some()
}

pub(super) fn read(account: &str) -> Option<Vec<u8>> {
    let target = target(account);
    let mut credential = ptr::null_mut();
    // SAFETY: target is NUL-terminated and the out pointer stays valid for the call.
    if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut credential) } == 0
        || credential.is_null()
    {
        return None;
    }
    // SAFETY: CredReadW owns the blob until CredFree. Copy it before releasing the allocation.
    unsafe {
        let record = &*credential;
        let value =
            (record.CredentialBlobSize > 0 && !record.CredentialBlob.is_null()).then(|| {
                slice::from_raw_parts(record.CredentialBlob, record.CredentialBlobSize as usize)
                    .to_vec()
            });
        CredFree(credential.cast());
        value
    }
}

/// Credential Manager keeps at most 2,560 bytes in one item, so a longer value is not kept.
pub(super) fn save(account: &str, value: &[u8]) -> bool {
    let mut target = target(account);
    let mut blob = zeroize::Zeroizing::new(value.to_vec());
    let record = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    // SAFETY: all pointers in record stay valid for the synchronous call.
    unsafe { CredWriteW(&record, 0) != 0 }
}

pub(super) fn delete(account: &str) {
    let target = target(account);
    // SAFETY: target is NUL-terminated and stays valid for the call.
    unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) };
}
