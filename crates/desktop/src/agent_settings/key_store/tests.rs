use std::{collections::HashMap, fs, sync::LazyLock};

use super::*;

type Items = HashMap<(PathBuf, &'static str), String>;

static ITEMS: LazyLock<Mutex<Items>> = LazyLock::new(Mutex::default);

/// The tests' credential store: one in memory, with a data folder's items apart from another's.
pub(in crate::agent_settings) struct Memory(pub(super) PathBuf);

impl Vault for Memory {
    fn read(&self, provider: KeyProvider) -> Result<Option<Zeroizing<String>>, String> {
        let items = ITEMS.lock().unwrap();
        let item = items.get(&(self.0.clone(), provider.key()));
        Ok(item.map(|key| Zeroizing::new(key.clone())))
    }

    fn write(&self, provider: KeyProvider, key: Option<&str>) -> Result<(), String> {
        let mut items = ITEMS.lock().unwrap();
        let item = (self.0.clone(), provider.key());
        match key {
            Some(key) => items.insert(item, key.to_owned()),
            None => items.remove(&item),
        };
        Ok(())
    }
}

/// A keyring that is not running.
struct Missing;

impl Vault for Missing {
    fn read(&self, _: KeyProvider) -> Result<Option<Zeroizing<String>>, String> {
        Err("No keyring.".into())
    }

    fn write(&self, _: KeyProvider, _: Option<&str>) -> Result<(), String> {
        Err("No keyring.".into())
    }
}

/// A store that says it kept a key, and did not.
struct Forgetful;

impl Vault for Forgetful {
    fn read(&self, _: KeyProvider) -> Result<Option<Zeroizing<String>>, String> {
        Ok(None)
    }

    fn write(&self, _: KeyProvider, _: Option<&str>) -> Result<(), String> {
        Ok(())
    }
}

/// A `.env` as an earlier Sid left it, with a line of the person's own.
const EARLIER: &str =
    "# mine\nOPENROUTER_API_KEY=sk-or-earlier\nOTHER=1\nOPENAI_API_KEY=sk-earlier\n";

fn folder_with(env: &str) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(".env"), env).unwrap();
    folder
}

fn file_of(folder: &tempfile::TempDir) -> String {
    fs::read_to_string(folder.path().join(".env")).unwrap()
}

#[test]
fn an_earlier_files_keys_move_to_the_store_and_leave_the_file() {
    let folder = folder_with(EARLIER);
    let keys = KeyStore::of(folder.path());
    keys.move_file_keys();
    assert_eq!(file_of(&folder), "# mine\nOTHER=1\n");
    let vault = Memory(folder.path().to_path_buf());
    let item = |provider| vault.read(provider).unwrap().map(|key| key.to_string());
    assert_eq!(
        item(KeyProvider::OpenRouter).as_deref(),
        Some("sk-or-earlier")
    );
    assert_eq!(item(KeyProvider::OpenAi).as_deref(), Some("sk-earlier"));
    // The next launch finds them in the store.
    let next = KeyStore::of(folder.path());
    next.move_file_keys();
    assert_eq!(
        next.kept().get(KeyProvider::OpenRouter),
        Some("sk-or-earlier")
    );
    assert_eq!(next.kept().get(KeyProvider::OpenAi), Some("sk-earlier"));
}

#[test]
fn a_new_key_goes_to_the_store_and_no_file_is_made() {
    let folder = tempfile::tempdir().unwrap();
    let keys = KeyStore::of(folder.path());
    keys.move_file_keys();
    assert!(keys.kept().in_use().is_none());
    keys.keep(KeyProvider::OpenRouter, "sk-or-new").unwrap();
    assert_eq!(keys.kept().get(KeyProvider::OpenRouter), Some("sk-or-new"));
    assert!(!folder.path().join(".env").exists());
    keys.remove(KeyProvider::OpenRouter).unwrap();
    assert!(keys.kept().in_use().is_none());
}

#[test]
fn a_line_written_by_hand_is_newer_than_the_stores_item() {
    let folder = tempfile::tempdir().unwrap();
    let keys = KeyStore::of(folder.path());
    keys.keep(KeyProvider::OpenRouter, "sk-or-stored").unwrap();
    fs::write(
        folder.path().join(".env"),
        "OPENROUTER_API_KEY=sk-or-hand\n",
    )
    .unwrap();
    assert_eq!(keys.kept().get(KeyProvider::OpenRouter), Some("sk-or-hand"));
    keys.remove(KeyProvider::OpenRouter).unwrap();
    assert!(keys.kept().in_use().is_none(), "removed from both");
}

#[test]
fn without_a_keyring_the_file_stays_and_is_read() {
    let folder = folder_with(EARLIER);
    let keys = KeyStore::over(folder.path(), Box::new(Missing));
    keys.move_file_keys();
    assert_eq!(file_of(&folder), EARLIER);
    assert_eq!(
        keys.kept().get(KeyProvider::OpenRouter),
        Some("sk-or-earlier")
    );
    assert_eq!(keys.failure().as_deref(), Some("No keyring."));
    assert!(keys.keep(KeyProvider::OpenRouter, "sk-or-new").is_err());
    assert_eq!(
        file_of(&folder),
        EARLIER,
        "a new key is not written in plain text"
    );
}

#[test]
fn a_line_stays_until_the_store_gives_its_key_back() {
    let folder = folder_with(EARLIER);
    let keys = KeyStore::over(folder.path(), Box::new(Forgetful));
    keys.move_file_keys();
    assert_eq!(file_of(&folder), EARLIER);
}
