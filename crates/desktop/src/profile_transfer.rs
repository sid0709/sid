mod remote;

use std::{
    fs::{File, OpenOptions},
    io::{Read as _, Write as _},
    num::NonZeroU32,
    path::Path,
};

use browser_core::ProfileTransfer;
use ring::{
    aead::{self, Aad, LessSafeKey, Nonce, UnboundKey},
    pbkdf2,
};
use zeroize::Zeroizing;

pub(crate) use remote::{Remote, synchronize};

const MAGIC: &[u8] = b"SID-PROFILE\x01";
const LIMIT: u64 = 16 * 1024 * 1024;

pub(crate) fn save(
    path: &Path,
    snapshot: &ProfileTransfer,
    passphrase: &str,
) -> Result<(), String> {
    let bytes = seal(snapshot, passphrase)?;
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options
        .open(path)
        .map_err(|error| format!("Could not create the archive ({error})."))?;
    if let Err(error) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(format!("Could not finish the archive ({error})."));
    }
    Ok(())
}

pub(crate) fn load(path: &Path, passphrase: &str) -> Result<ProfileTransfer, String> {
    let file =
        File::open(path).map_err(|error| format!("Could not open the archive ({error})."))?;
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("Could not read the archive ({error})."))?;
    unseal(&bytes, passphrase)
}

fn seal(snapshot: &ProfileTransfer, passphrase: &str) -> Result<Vec<u8>, String> {
    let mut salt = [0; 16];
    let mut nonce = [0; 12];
    getrandom::fill(&mut salt)
        .and_then(|_| getrandom::fill(&mut nonce))
        .map_err(|_| "Could not generate encryption data.")?;
    let header = [MAGIC, salt.as_slice(), nonce.as_slice()].concat();
    let mut bytes = Zeroizing::new(
        serde_json::to_vec(snapshot).map_err(|_| "Could not prepare the profile data.")?,
    );
    if bytes.len() as u64 + (header.len() + 16) as u64 > LIMIT {
        return Err("The profile data is too large to transfer.".into());
    }
    key(&salt, passphrase)?
        .seal_in_place_append_tag(
            Nonce::assume_unique_for_key(nonce),
            Aad::from(&header),
            &mut *bytes,
        )
        .map_err(|_| "Could not encrypt the profile data.")?;
    Ok([header.as_slice(), bytes.as_slice()].concat())
}

fn unseal(bytes: &[u8], passphrase: &str) -> Result<ProfileTransfer, String> {
    if bytes.len() as u64 > LIMIT {
        return Err("The archive is too large.".into());
    }
    let data = bytes
        .strip_prefix(MAGIC)
        .ok_or("This is not a supported Sid archive.")?;
    let (salt, rest) = data
        .split_first_chunk::<16>()
        .ok_or("The archive is incomplete.")?;
    let (nonce, encrypted) = rest
        .split_first_chunk::<12>()
        .ok_or("The archive is incomplete.")?;
    let mut plaintext = Zeroizing::new(encrypted.to_vec());
    let data = key(salt, passphrase)?
        .open_in_place(
            Nonce::assume_unique_for_key(*nonce),
            Aad::from(&bytes[..MAGIC.len() + 28]),
            &mut plaintext,
        )
        .map_err(|_| "The passphrase did not unlock this archive.")?;
    serde_json::from_slice(data).map_err(|_| "The archive contains invalid profile data.".into())
}

fn key(salt: &[u8], passphrase: &str) -> Result<LessSafeKey, String> {
    const ITERATIONS: NonZeroU32 = NonZeroU32::new(600_000).unwrap();
    let mut bytes = Zeroizing::new([0; 32]);
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        ITERATIONS,
        salt,
        passphrase.as_bytes(),
        &mut *bytes,
    );
    let key = UnboundKey::new(&aead::AES_256_GCM, bytes.as_slice())
        .map_err(|_| "Could not create the archive key.")?;
    Ok(LessSafeKey::new(key))
}
