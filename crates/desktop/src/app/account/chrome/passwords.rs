//! Chrome's saved passwords on macOS. Chrome keeps them in `Login Data` (and, for passwords saved
//! to the Google account, `Login Data For Account`), each sealed with AES-128-CBC under a key made
//! from its "Chrome Safe Storage" Keychain item. macOS asks the person once whether Sid may use
//! that item, as it does for any browser that imports from Chrome.

use std::{collections::HashSet, num::NonZeroU32, path::Path};

use aes::cipher::{BlockDecryptMut, KeyIvInit, block_padding::Pkcs7};
use rusqlite::{Connection, OpenFlags};

use crate::private_data::{Login, secure_origin};

const KEYCHAIN_SERVICE: &str = "Chrome Safe Storage";
const KEYCHAIN_ACCOUNT: &str = "Chrome";
/// Chromium's `OSCryptImpl` on macOS: PBKDF2-HMAC-SHA1 over the Keychain password.
const SALT: &[u8] = b"saltysalt";
const ROUNDS: u32 = 1003;
/// What Chromium puts before each sealed value on macOS.
const VERSION: &[u8] = b"v10";
/// The longest password and username Sid keeps, as for a CSV import.
const LONGEST_PASSWORD: usize = 2048;
const LONGEST_NAME: usize = 400;

type Decryptor = cbc::Decryptor<aes::Aes128>;

/// A saved sign-in as Chrome keeps it: the page's address and the sealed password.
struct Row {
    origin: String,
    username: String,
    sealed: Vec<u8>,
}

/// The sign-ins of Chrome's profile at `profile` that `saved` does not have yet.
pub(super) fn read(profile: &Path, saved: &[(String, String)]) -> Result<Vec<Login>, String> {
    let mut rows = Vec::new();
    for name in ["Login Data", "Login Data For Account"] {
        let path = profile.join(name);
        if path.is_file() {
            rows.extend(rows_of(&path).map_err(|error| error.to_string())?);
        }
    }
    let mut known: HashSet<(String, String)> = saved.iter().cloned().collect();
    rows.retain(|row| {
        !row.sealed.is_empty()
            && secure_origin(&row.origin)
            .is_some_and(|origin| !known.contains(&(origin, row.username.clone())))
    });
    // Ask the Keychain only when there is something to open.
    if rows.is_empty() {
        return Ok(Vec::new());
    }
    let secret = keychain_secret()?;
    Ok(logins(rows, &key(&secret), &mut known))
}

fn rows_of(path: &Path) -> Result<Vec<Row>, rusqlite::Error> {
    // Chrome holds the database open: read a copy, as for history.
    let copy = crate::profile_picker::import::sources::snapshot(path)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
    let db = Connection::open_with_flags(
        &copy.1,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    let mut query = db.prepare(
        "SELECT origin_url, COALESCE(username_value, ''), password_value FROM logins WHERE blacklisted_by_user = 0 ORDER BY date_last_used DESC",
    )?;
    query
        .query_map([], |row| {
            Ok(Row {
                origin: row.get(0)?,
                username: row.get(1)?,
                sealed: row.get::<_, Option<Vec<u8>>>(2)?.unwrap_or_default(),
            })
        })?
        .collect()
}

fn keychain_secret() -> Result<Vec<u8>, String> {
    security_framework::passwords::get_generic_password(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
        .map_err(|error| {
            format!("Chrome's passwords stay in Chrome: macOS did not let Sid read Chrome's key ({error}).")
        })
}

/// The AES key Chromium makes from its Keychain password.
fn key(secret: &[u8]) -> [u8; 16] {
    let mut key = [0; 16];
    let rounds = NonZeroU32::new(ROUNDS).unwrap_or(NonZeroU32::MIN);
    ring::pbkdf2::derive(
        ring::pbkdf2::PBKDF2_HMAC_SHA1,
        rounds,
        SALT,
        secret,
        &mut key,
    );
    key
}

/// A password Chromium sealed with `key`; none when it is not one.
fn open(sealed: &[u8], key: &[u8; 16]) -> Option<String> {
    let body = sealed.strip_prefix(VERSION)?;
    let plain = Decryptor::new(key.into(), &[b' '; 16].into())
        .decrypt_padded_vec_mut::<Pkcs7>(body)
        .ok()?;
    String::from_utf8(plain).ok()
}

fn logins(rows: Vec<Row>, key: &[u8; 16], known: &mut HashSet<(String, String)>) -> Vec<Login> {
    rows.into_iter()
        .filter_map(|row| {
            let origin = secure_origin(&row.origin)?;
            let username = row.username.trim().to_owned();
            let password = open(&row.sealed, key)?;
            let fits = !password.is_empty()
                && password.len() <= LONGEST_PASSWORD
                && username.len() <= LONGEST_NAME
                && !username.contains('\0');
            (fits && known.insert((origin.clone(), username.clone()))).then_some(Login {
                origin,
                username,
                password,
                totp: None,
                older_sync_version: false,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use aes::cipher::BlockEncryptMut;

    use super::*;

    fn seal(password: &str, key: &[u8; 16]) -> Vec<u8> {
        let mut sealed = VERSION.to_vec();
        sealed.extend(
            cbc::Encryptor::<aes::Aes128>::new(key.into(), &[b' '; 16].into())
                .encrypt_padded_vec_mut::<Pkcs7>(password.as_bytes()),
        );
        sealed
    }

    #[test]
    fn the_key_is_chromiums() {
        // PBKDF2-HMAC-SHA1("peanuts", "saltysalt", 1003, 16 bytes), worked out apart from Sid.
        let key = key(b"peanuts");
        assert_eq!(
            key,
            [
                0xd9, 0xa0, 0x9d, 0x49, 0x9b, 0x4e, 0x1b, 0x74, 0x61, 0xf2, 0x8e, 0x67, 0x97,
                0x2c, 0x6d, 0xbd
            ]
        );
        assert_eq!(open(&seal("hunter2", &key), &key).as_deref(), Some("hunter2"));
        // Another key, an unknown version or a cut value opens nothing.
        assert_eq!(open(&seal("hunter2", &key), &[7; 16]), None);
        assert_eq!(open(b"v11abc", &key), None);
        assert_eq!(open(&seal("hunter2", &key)[..10], &key), None);
    }

    #[test]
    fn sign_ins_for_https_sites_come_once_and_skip_what_is_saved() {
        let key = key(b"secret");
        let row = |origin: &str, username: &str, password: &str| Row {
            origin: origin.into(),
            username: username.into(),
            sealed: seal(password, &key),
        };
        let rows = vec![
            row("https://mail.example/login", "me", "one"),
            row("https://mail.example/other", "me", "older"),
            row("https://saved.example/", "me", "two"),
            row("http://plain.example/", "me", "three"),
            row("android://hash@com.example/", "me", "four"),
            row("https://empty.example/", "me", ""),
        ];
        let mut known = HashSet::from([("https://saved.example".to_owned(), "me".to_owned())]);
        let logins = logins(rows, &key, &mut known);
        let found: Vec<_> = logins
            .iter()
            .map(|login| (login.origin.as_str(), login.password.as_str()))
            .collect();
        assert_eq!(found, [("https://mail.example", "one")]);
    }

    #[test]
    fn a_profile_without_sign_ins_never_asks_the_keychain() {
        let folder = tempfile::tempdir().unwrap();
        let db = Connection::open(folder.path().join("Login Data")).unwrap();
        db.execute_batch(
            "CREATE TABLE logins (origin_url TEXT, username_value TEXT, password_value BLOB, blacklisted_by_user INTEGER, date_last_used INTEGER);
             INSERT INTO logins VALUES ('https://never.example/', '', NULL, 1, 0);
             INSERT INTO logins VALUES ('https://saved.example/', 'me', x'00', 0, 0);",
        )
        .unwrap();
        drop(db);
        let saved = [("https://saved.example".to_owned(), "me".to_owned())];
        assert!(read(folder.path(), &saved).unwrap().is_empty());
    }
}
