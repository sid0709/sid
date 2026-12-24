// The Linux and Windows modules only call `platform_linux` and `platform_windows`, which exist on
// every host, so tests build them everywhere: the Mac type-checks them too.
#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "windows", test))]
mod windows;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use macos as system;
#[cfg(target_os = "windows")]
use windows as system;

use std::{
    io,
    path::{Path, PathBuf},
    sync::Mutex,
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::digest::{SHA256, digest};
use zeroize::Zeroizing;

const SERVICE: &str = "org.sid.browser.private-data";
const PROXY_SERVICE: &str = "org.sid.browser.proxy";
const CRASH_SERVICE: &str = "org.sid.browser.crash-reports";
static CREATION: Mutex<()> = Mutex::new(());

/// A folder's name in the credential store: a fingerprint of its path.
fn folder_account(path: &Path) -> Result<String, String> {
    let name = resolved(path).map_err(|error| error.to_string())?;
    Ok(URL_SAFE_NO_PAD.encode(digest(&SHA256, name.as_os_str().as_encoded_bytes())))
}

/// `path` with its links resolved. A new profile's window asks for the folder's secrets before
/// the folder is made (at the profile's first save): the part of the path that exists is
/// resolved and the rest kept as written, which is what the folder resolves to once it is made.
fn resolved(path: &Path) -> io::Result<PathBuf> {
    match path.canonicalize() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            match (path.parent(), path.file_name()) {
                (Some(parent), Some(name)) => Ok(resolved(parent)?.join(name)),
                _ => Err(error),
            }
        }
        result => result,
    }
}

pub(crate) fn crash_key(root: &Path) -> Result<Option<Zeroizing<String>>, String> {
    let account = folder_account(root)?;
    system::read(CRASH_SERVICE, &account)?
        .map(|secret| {
            String::from_utf8(secret)
                .map(Zeroizing::new)
                .map_err(|_| "The crash report key is invalid.".into())
        })
        .transpose()
}

pub(crate) fn set_crash_key(root: &Path, key: &str) -> Result<(), String> {
    system::save(
        CRASH_SERVICE,
        &folder_account(root)?,
        "Sid crash report key",
        key.as_bytes(),
    )
}

/// The password of a profile's proxy, kept apart from the profile's settings; empty when
/// there is none. `root` is the app's data folder.
pub(crate) fn proxy_password(root: &Path, profile: u64) -> Result<String, String> {
    let account = format!("{}:{profile}", folder_account(root)?);
    let Some(secret) = system::read(PROXY_SERVICE, &account)? else {
        return Ok(String::new());
    };
    String::from_utf8(secret).map_err(|_| "The proxy password is invalid.".into())
}

/// Keeps a profile's proxy password, or forgets it when it is empty.
pub(crate) fn set_proxy_password(root: &Path, profile: u64, password: &str) -> Result<(), String> {
    let account = format!("{}:{profile}", folder_account(root)?);
    if password.is_empty() {
        system::delete(PROXY_SERVICE, &account)
    } else {
        system::save(
            PROXY_SERVICE,
            &account,
            "Sid proxy password",
            password.as_bytes(),
        )
    }
}

pub(super) fn load(path: &Path, create: bool) -> Result<Zeroizing<[u8; 32]>, String> {
    let account = folder_account(path)?;
    let _lock = CREATION.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(key) = system::read(SERVICE, &account)? {
        let key = Zeroizing::new(key);
        let bytes = URL_SAFE_NO_PAD
            .decode(key.as_slice())
            .map_err(|_| "The profile key is invalid.")?;
        let bytes = Zeroizing::new(bytes);
        let array =
            <[u8; 32]>::try_from(bytes.as_slice()).map_err(|_| "The profile key is invalid.")?;
        return Ok(Zeroizing::new(array));
    }
    if !create {
        return Err(
            "The encryption key for this profile is missing from the system credential store."
                .into(),
        );
    }
    let mut key = Zeroizing::new([0; 32]);
    getrandom::fill(&mut *key).map_err(|_| "Could not generate the profile key.")?;
    let text = Zeroizing::new(URL_SAFE_NO_PAD.encode(key.as_slice()));
    system::save(
        SERVICE,
        &account,
        "Sid profile encryption key",
        text.as_bytes(),
    )?;
    Ok(key)
}

const ACCOUNT_SERVICE: &str = "org.sid.browser.account";

pub(crate) fn account_session(folder: &Path) -> account::Result<Option<Zeroizing<Vec<u8>>>> {
    let profile = folder_account(folder).map_err(account::Error::Store)?;
    system::read(ACCOUNT_SERVICE, &profile)
        .map(|secret| secret.map(Zeroizing::new))
        .map_err(account::Error::Store)
}

pub(crate) fn set_account_session(folder: &Path, value: Option<&[u8]>) -> account::Result<()> {
    let profile = folder_account(folder).map_err(account::Error::Store)?;
    match value {
        Some(secret) => system::save(ACCOUNT_SERVICE, &profile, "Sid account session", secret),
        None => system::delete(ACCOUNT_SERVICE, &profile),
    }
    .map_err(account::Error::Store)
}

const MODEL_KEY_SERVICE: &str = "org.sid.browser.model-key";

/// A model provider's key of the data folder `root`, when one is kept. The benchmark's tools name
/// the item the same way (`bench/leaderboard/keys.py`).
fn model_key_account(root: &Path, provider: &str) -> Result<String, String> {
    Ok(format!("{}:{provider}", folder_account(root)?))
}

pub(crate) fn model_key(root: &Path, provider: &str) -> Result<Option<Zeroizing<String>>, String> {
    let account = model_key_account(root, provider)?;
    system::read(MODEL_KEY_SERVICE, &account)?
        .map(|secret| {
            String::from_utf8(secret)
                .map(Zeroizing::new)
                .map_err(|_| "The model key is invalid.".into())
        })
        .transpose()
}

/// Keeps a model provider's key, or forgets it with none.
pub(crate) fn set_model_key(root: &Path, provider: &str, key: Option<&str>) -> Result<(), String> {
    let account = model_key_account(root, provider)?;
    match key {
        Some(key) => system::save(MODEL_KEY_SERVICE, &account, "Sid model key", key.as_bytes()),
        None => system::delete(MODEL_KEY_SERVICE, &account),
    }
}

const WEB_RISK_SERVICE: &str = "org.sid.browser.web-risk";

pub(crate) fn valid_web_risk_key(key: &str) -> bool {
    (16..=512).contains(&key.len())
        && key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

pub(crate) fn web_risk_key(folder: &Path) -> Result<Option<Zeroizing<String>>, String> {
    let profile = folder_account(folder)?;
    let Some(bytes) = system::read(WEB_RISK_SERVICE, &profile)? else {
        return Ok(None);
    };
    let bytes = Zeroizing::new(bytes);
    let key = std::str::from_utf8(&bytes)
        .ok()
        .filter(|key| valid_web_risk_key(key))
        .ok_or_else(|| "Invalid Google Web Risk key in credential store".to_owned())?;
    Ok(Some(Zeroizing::new(key.to_owned())))
}

pub(crate) fn set_web_risk_key(folder: &Path, key: Option<&str>) -> Result<(), String> {
    let profile = folder_account(folder)?;
    match key {
        Some(key) if valid_web_risk_key(key) => system::save(
            WEB_RISK_SERVICE,
            &profile,
            "Sid Google Web Risk API key",
            key.as_bytes(),
        ),
        Some(_) => Err("Invalid Google Web Risk key".into()),
        None => system::delete(WEB_RISK_SERVICE, &profile),
    }
}

#[cfg(test)]
mod tests {
    use super::folder_account;

    #[test]
    fn a_new_profile_folder_has_its_name_before_it_is_made() {
        let root = tempfile::tempdir().unwrap();
        // The temporary folder of macOS is behind a link (/var is /private/var): the name
        // resolves it whether or not the profile's folder exists yet.
        let folder = root.path().join("profiles").join("2");
        let before = folder_account(&folder).unwrap();
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(folder_account(&folder).unwrap(), before);
        let resolved = root.path().canonicalize().unwrap().join("profiles/2");
        assert_eq!(folder_account(&resolved).unwrap(), before);
        assert_ne!(
            folder_account(&root.path().join("profiles/3")).unwrap(),
            before
        );
        // A missing folder followed by `..` names no folder.
        assert!(folder_account(&root.path().join("missing").join("..")).is_err());
    }
}
