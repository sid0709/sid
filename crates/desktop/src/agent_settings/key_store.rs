//! Where the model keys are kept: the system's credential store (Windows Credential Manager, the
//! macOS Keychain, the Linux keyring), one item for each provider of each data folder.
//!
//! An earlier Sid kept them in plain text, as lines of `<data>/.env`. Those are moved into the
//! store, and a line is taken out of the file only once the store gives the key back. A line
//! someone writes there by hand is still read, and is moved at the next launch.

use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};

use zeroize::Zeroizing;

use super::model_key::{self, Kept, KeyProvider};

/// How long a store that could not be read is left alone: asking it can open the desktop's prompt.
const ASK_AGAIN: Duration = Duration::from_secs(30);

/// The system's credential store, as far as one data folder's model keys go.
pub(super) trait Vault: Send + Sync {
    fn read(&self, provider: KeyProvider) -> Result<Option<Zeroizing<String>>, String>;
    /// Keeps `key`; none forgets what is kept.
    fn write(&self, provider: KeyProvider, key: Option<&str>) -> Result<(), String>;
}

/// The store of this computer. The tests have one in memory, and leave this one alone.
#[cfg_attr(test, allow(dead_code))]
struct System(PathBuf);

#[cfg_attr(test, allow(dead_code))]
impl Vault for System {
    fn read(&self, provider: KeyProvider) -> Result<Option<Zeroizing<String>>, String> {
        crate::private_data::model_key(&self.0, provider.key())
    }

    fn write(&self, provider: KeyProvider, key: Option<&str>) -> Result<(), String> {
        crate::private_data::set_model_key(&self.0, provider.key(), key)
    }
}

/// What the store said when it was last asked.
enum Held {
    Read(Kept),
    Failed(String, Instant),
}

/// The model keys of one data folder.
pub(super) struct KeyStore {
    /// The `.env` an earlier Sid kept them in.
    file: PathBuf,
    vault: Box<dyn Vault>,
    held: Mutex<Option<Held>>,
}

impl KeyStore {
    /// The keys of the data folder `root`.
    pub(super) fn of(root: &Path) -> Self {
        // The tests keep their keys in memory: nothing of theirs reaches the person's own store.
        #[cfg(not(test))]
        let vault = System(root.to_path_buf());
        #[cfg(test)]
        let vault = tests::Memory(root.to_path_buf());
        Self::over(root, Box::new(vault))
    }

    fn over(root: &Path, vault: Box<dyn Vault>) -> Self {
        Self {
            file: root.join(".env"),
            vault,
            held: Mutex::new(None),
        }
    }

    /// The keys in use: for each provider a line of `.env`, which is newer than the store's item
    /// when it is there, else the store's.
    pub(super) fn kept(&self) -> Kept {
        model_key::kept(&self.file).or(&self.stored())
    }

    /// Why the store's keys are not known, when it could not be read.
    pub(super) fn failure(&self) -> Option<String> {
        match self.held().as_ref() {
            Some(Held::Failed(error, _)) => Some(error.clone()),
            _ => None,
        }
    }

    /// Keeps `key` in the store, and takes the provider's line out of `.env`.
    pub(super) fn keep(&self, provider: KeyProvider, key: &str) -> Result<(), String> {
        let written = self.vault.write(provider, Some(key)).and_then(|()| {
            let back = self.vault.read(provider)?;
            (back.as_ref().map(|back| back.as_str()) == Some(key))
                .then_some(())
                .ok_or_else(|| "The credential store did not keep the key.".to_owned())
        });
        self.forget();
        written?;
        self.take_out_of_file(provider)
    }

    /// Forgets the provider's key, wherever it is.
    pub(super) fn remove(&self, provider: KeyProvider) -> Result<(), String> {
        self.take_out_of_file(provider)?;
        let removed = self.vault.write(provider, None);
        self.forget();
        removed
    }

    /// Moves the keys `.env` holds in plain text into the store. When the store cannot be used the
    /// file stays as it was, and is read.
    pub(super) fn move_file_keys(&self) {
        let file = model_key::kept(&self.file);
        for provider in KeyProvider::ALL {
            if let Some(key) = file.get(provider)
                && let Err(error) = self.keep(provider, key)
            {
                eprintln!(
                    "Sid: could not move the {} key out of .env: {error}",
                    provider.title()
                );
            }
        }
    }

    /// The store's keys, asked for once and remembered until one changes.
    fn stored(&self) -> Kept {
        let mut held = self.held();
        match held.as_ref() {
            Some(Held::Read(kept)) => return kept.clone(),
            Some(Held::Failed(_, at)) if at.elapsed() < ASK_AGAIN => return Kept::default(),
            _ => {}
        }
        let mut kept = Kept::default();
        for provider in KeyProvider::ALL {
            match self.vault.read(provider) {
                Ok(key) => kept.set(provider, key),
                Err(error) => {
                    *held = Some(Held::Failed(error, Instant::now()));
                    return Kept::default();
                }
            }
        }
        *held = Some(Held::Read(kept.clone()));
        kept
    }

    fn forget(&self) {
        *self.held() = None;
    }

    fn held(&self) -> MutexGuard<'_, Option<Held>> {
        self.held.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// Takes the provider's line out of `.env`, every other line kept. A file without one is left
    /// alone.
    fn take_out_of_file(&self, provider: KeyProvider) -> Result<(), String> {
        if model_key::kept(&self.file).get(provider).is_none() {
            return Ok(());
        }
        model_key::keep(None, provider, &self.file)
            .map_err(|error| format!("Sid's .env file could not be written: {error}"))
    }
}

#[cfg(test)]
pub(super) mod tests;
