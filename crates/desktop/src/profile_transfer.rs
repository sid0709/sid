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

/// What every archive starts with, then one byte: the archive's format.
const PREFIX: &[u8] = b"SID-PROFILE";
/// The library alone: bookmarks, history, reading list and shortcuts. What a sync writes, and
/// what every Sid before the formats were numbered wrote, so that a device that has not
/// updated reads it still.
const LIBRARY_FORMAT: u8 = 1;
/// The library with the profile's settings and the keys the person gave the browser's
/// commands. What an exported copy is.
const FULL_FORMAT: u8 = 2;
/// The newest format this Sid reads. A newer one is refused rather than read with parts
/// dropped.
const NEWEST_FORMAT: u8 = FULL_FORMAT;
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
    let format = if snapshot.has_settings() || !snapshot.key_shortcuts().is_empty() {
        FULL_FORMAT
    } else {
        LIBRARY_FORMAT
    };
    let header = [
        PREFIX,
        std::slice::from_ref(&format),
        salt.as_slice(),
        nonce.as_slice(),
    ]
    .concat();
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
        .strip_prefix(PREFIX)
        .ok_or("This is not a supported Sid archive.")?;
    let (&format, data) = data.split_first().ok_or("The archive is incomplete.")?;
    if format == 0 {
        return Err("This is not a supported Sid archive.".into());
    }
    if format > NEWEST_FORMAT {
        return Err(crate::locale::phrase(
            "This archive was made by a newer version of Sid (archive format {}). Update Sid to open it.",
            &[&format],
        ));
    }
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
            // The prefix, the format, the salt and the nonce: changing any of them fails here.
            Aad::from(&bytes[..PREFIX.len() + 1 + 28]),
            &mut plaintext,
        )
        .map_err(|_| "The passphrase did not unlock this archive, or the file was changed.")?;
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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use browser_core::{Bookmark, ImportMode, Link, Profile};

    use super::*;

    const PASSPHRASE: &str = "correct horse battery";

    /// A copy a person exports: the library, the settings and their own keys.
    fn exported() -> ProfileTransfer {
        let mut profile = Profile::default();
        profile
            .bookmarks
            .push(Bookmark::Page(Link::new("Example", "https://example.com/")));
        profile.preferences.web.zoom = 125;
        ProfileTransfer::capture(&profile).with_settings(
            &profile,
            BTreeMap::from([("new-tab".to_owned(), "cmd-shift-y".to_owned())]),
        )
    }

    fn refusal(opened: Result<ProfileTransfer, String>) -> String {
        match opened {
            Ok(_) => panic!("the archive was opened"),
            Err(error) => error,
        }
    }

    #[test]
    fn an_exported_copy_comes_back_through_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("Sid.profile");
        save(&path, &exported(), PASSPHRASE).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(&bytes[..PREFIX.len()], PREFIX);
        assert_eq!(bytes[PREFIX.len()], FULL_FORMAT);
        // The file holds nothing readable.
        assert!(!bytes.windows(7).any(|window| window == b"example"));

        let loaded = load(&path, PASSPHRASE).unwrap();
        let mut restored = Profile::default();
        loaded.import(&mut restored, ImportMode::Replace).unwrap();
        assert_eq!(restored.preferences.web.zoom, 125);
        assert_eq!(restored.bookmarks.len(), 1);
        assert_eq!(
            loaded.key_shortcuts().get("new-tab").map(String::as_str),
            Some("cmd-shift-y")
        );
        // A copy is never written over a file that is there.
        assert!(save(&path, &exported(), PASSPHRASE).is_err());
    }

    #[test]
    fn a_sync_stays_in_the_format_every_device_reads() {
        let library = ProfileTransfer::capture(&Profile::default());
        let bytes = seal(&library, PASSPHRASE).unwrap();
        // Byte for byte the start of the archives written before formats were numbered.
        assert_eq!(&bytes[..PREFIX.len() + 1], b"SID-PROFILE\x01");
        assert!(!unseal(&bytes, PASSPHRASE).unwrap().has_settings());
    }

    #[test]
    fn a_newer_format_is_refused_not_read_with_parts_dropped() {
        let mut bytes = seal(&exported(), PASSPHRASE).unwrap();
        bytes[PREFIX.len()] = NEWEST_FORMAT + 1;
        let error = refusal(unseal(&bytes, PASSPHRASE));
        assert!(error.contains("newer version of Sid"), "{error}");
        assert!(error.contains(&format!("{}", NEWEST_FORMAT + 1)), "{error}");
        // The format is the first thing read, so the passphrase does not matter to it.
        assert!(refusal(unseal(&bytes, "another passphrase")).contains("newer version"));
        // A format that was never written is not a Sid archive.
        bytes[PREFIX.len()] = 0;
        assert!(refusal(unseal(&bytes, PASSPHRASE)).contains("not a supported"));
    }

    #[test]
    fn the_wrong_passphrase_opens_nothing() {
        let bytes = seal(&exported(), PASSPHRASE).unwrap();
        let error = refusal(unseal(&bytes, "not the same passphrase"));
        assert!(error.contains("passphrase did not unlock"), "{error}");
        assert!(unseal(&bytes, PASSPHRASE).is_ok());
    }

    #[test]
    fn a_changed_file_is_refused_wherever_it_was_changed() {
        let bytes = seal(&exported(), PASSPHRASE).unwrap();
        let salt = PREFIX.len() + 1;
        for position in [salt, salt + 16, salt + 28, bytes.len() / 2, bytes.len() - 1] {
            let mut changed = bytes.clone();
            changed[position] ^= 1;
            let error = refusal(unseal(&changed, PASSPHRASE));
            assert!(
                error.contains("or the file was changed"),
                "{position}: {error}"
            );
        }
        // The format is part of what the tag covers: an exported copy made to pass for the
        // first format, which every Sid reads, does not open either.
        let mut older = bytes.clone();
        older[PREFIX.len()] = LIBRARY_FORMAT;
        let error = refusal(unseal(&older, PASSPHRASE));
        assert!(error.contains("or the file was changed"), "{error}");
    }

    #[test]
    fn a_file_that_is_not_a_whole_archive_is_refused() {
        let bytes = seal(&exported(), PASSPHRASE).unwrap();
        assert!(refusal(unseal(b"not an archive", PASSPHRASE)).contains("not a supported"));
        assert!(refusal(unseal(&bytes[..PREFIX.len()], PASSPHRASE)).contains("incomplete"));
        assert!(refusal(unseal(&bytes[..PREFIX.len() + 20], PASSPHRASE)).contains("incomplete"));
        assert!(refusal(unseal(&vec![0; LIMIT as usize + 1], PASSPHRASE)).contains("too large"));
        // Cut short, it no longer matches its tag.
        assert!(unseal(&bytes[..bytes.len() - 1], PASSPHRASE).is_err());
    }
}
