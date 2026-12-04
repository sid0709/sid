#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use macos as system;
#[cfg(target_os = "windows")]
use windows as system;

use std::{path::Path, sync::Mutex};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::digest::{SHA256, digest};
use zeroize::Zeroizing;

const SERVICE: &str = "org.sid.browser.private-data";
static CREATION: Mutex<()> = Mutex::new(());

pub(super) fn load(path: &Path, create: bool) -> Result<Zeroizing<[u8; 32]>, String> {
    let name = path.canonicalize().map_err(|error| error.to_string())?;
    let account = URL_SAFE_NO_PAD.encode(digest(&SHA256, name.as_os_str().as_encoded_bytes()));
    let _lock = CREATION.lock().unwrap_or_else(|error| error.into_inner());
    if let Some(key) = system::read(&account)? {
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
    system::save(&account, text.as_bytes())?;
    Ok(key)
}
