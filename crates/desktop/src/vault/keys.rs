//! The values of the person's Key Vault in the system's credential store (`sid_harness::keys::KeyValues`,
//! docs/diary-memory-keys.md §6.2): one item for each part of an entry, beside the vault's private notes, under an
//! account that names the profile's folder and the part (`<profile>:key:<name>.<part>`), so that two profiles never
//! share one. For a run, a card's part is read only after the person confirms it is them (Touch ID or the Mac's
//! password, as for filling a saved card), once a card for the run. The vault's private notes move in here.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::Mutex,
};

use memory_vault::{SecretStore, Store};
use sid_harness::keys::{self, KeyKind, KeyValues, NewKey};
use zeroize::Zeroizing;

/// Whether the person confirms it is them before a card is used for a run.
type Presence = Box<dyn Fn() -> bool + Send + Sync>;

pub(crate) struct KeyCredentials {
    store: Box<dyn SecretStore + Send + Sync>,
    folder: PathBuf,
    presence: Option<Presence>,
    /// The cards the person confirmed for this run.
    confirmed: Mutex<HashSet<String>>,
}

impl KeyCredentials {
    /// The Key Vault's values of the profile kept in `folder`, for Settings: read without asking.
    pub(crate) fn of(folder: &Path) -> Self {
        Self::over(Box::new(super::credentials::Credentials::of(folder)), folder, None)
    }

    /// The same values for a run: a card's part only once the person confirmed it is them.
    pub(crate) fn for_runs(folder: &Path) -> Self {
        let presence: Presence =
            Box::new(|| futures::executor::block_on(crate::private_data::confirm_card_use()).is_ok());
        Self::over(Box::new(super::credentials::Credentials::of(folder)), folder, Some(presence))
    }

    fn over(store: Box<dyn SecretStore + Send + Sync>, folder: &Path, presence: Option<Presence>) -> Self {
        Self {
            store,
            folder: folder.to_path_buf(),
            presence,
            confirmed: Mutex::new(HashSet::new()),
        }
    }

    fn account(name: &str, part: &str) -> String {
        format!("key:{name}.{part}")
    }

    /// Whether `name` may be read now: not a card, or a card the person confirmed for this run.
    fn confirmed(&self, name: &str) -> bool {
        let Some(presence) = &self.presence else {
            return true;
        };
        let card = keys::load(&self.folder)
            .get(name)
            .is_some_and(|entry| entry.kind == KeyKind::Card);
        let mut confirmed = self.confirmed.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !card || confirmed.contains(name) {
            return true;
        }
        if presence() {
            confirmed.insert(name.to_owned());
            return true;
        }
        false
    }
}

impl KeyValues for KeyCredentials {
    fn value(&self, name: &str, part: &str) -> Option<Zeroizing<String>> {
        if !self.confirmed(name) {
            return None;
        }
        self.store.get(&Self::account(name, part)).map(Zeroizing::new)
    }

    fn set(&self, name: &str, part: &str, value: &str) -> bool {
        self.store.set(&Self::account(name, part), value)
    }

    fn delete(&self, name: &str, part: &str) {
        self.store.delete(&Self::account(name, part));
    }
}

/// Moves the vault's private notes into the Key Vault kept in `folder`: each becomes an entry of kind text, for any
/// https page and asked about every time, as it behaved; its note goes once the Key Vault reads the value back the
/// same. How many were moved.
pub(super) fn move_private_notes(store: &mut Store, folder: &Path, values: &dyn KeyValues, now_ms: u64) -> usize {
    let words = store.allowed_secrets();
    let notes: Vec<(String, String)> = store
        .entries()
        .iter()
        .filter(|entry| entry.is_private_note() && words.contains_key(&entry.id))
        .map(|entry| (entry.id.clone(), entry.path.clone()))
        .collect();
    let mut moved = 0;
    for (id, path) in notes {
        let value = Zeroizing::new(words[&id].clone());
        let label = path.rsplit('/').next().unwrap_or(&path).to_owned();
        let key = NewKey {
            label,
            kind: KeyKind::Text,
            ..NewKey::default()
        };
        let given = [("value".to_owned(), value.clone())];
        let entry = match keys::create(folder, values, key, &given, now_ms) {
            Ok(entry) => entry,
            Err(error) => {
                eprintln!("Sid: a private note could not move to the Key Vault: {error}");
                continue;
            }
        };
        if values.value(&entry.name, "value").as_deref() == Some(&value) {
            store.remove(&id);
            moved += 1;
        }
    }
    if moved > 0 {
        store.flush();
    }
    moved
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, sync::Arc};

    use super::*;

    /// The system's credential store, as a map shared by every handle of it.
    #[derive(Clone, Default)]
    struct Kept(Arc<Mutex<BTreeMap<String, String>>>);

    impl SecretStore for Kept {
        fn has(&self, key: &str) -> bool {
            self.0.lock().unwrap().contains_key(key)
        }
        fn get(&self, key: &str) -> Option<String> {
            self.0.lock().unwrap().get(key).cloned()
        }
        fn set(&self, key: &str, value: &str) -> bool {
            self.0.lock().unwrap().insert(key.into(), value.into());
            true
        }
        fn delete(&self, key: &str) {
            self.0.lock().unwrap().remove(key);
        }
    }

    const VISA: &[(&str, &str)] = &[
        ("number", "4242 4242 4242 4242"),
        ("expiry", "12/29"),
        ("cvc", "123"),
        ("holder", "Jane Doe"),
    ];

    #[test]
    fn a_card_is_read_for_a_run_only_once_the_person_confirmed_it_once() {
        let folder = tempfile::tempdir().unwrap();
        let kept = Kept::default();
        let settings = KeyCredentials::over(Box::new(kept.clone()), folder.path(), None);
        let card = NewKey {
            label: "Visa".into(),
            kind: KeyKind::Card,
            ..NewKey::default()
        };
        let given: Vec<_> = VISA
            .iter()
            .map(|(part, value)| (part.to_string(), Zeroizing::new(value.to_string())))
            .collect();
        keys::create(folder.path(), &settings, card, &given, 1).unwrap();
        assert!(kept.has("key:visa.number"), "kept under the Key Vault's account");
        let asked = Arc::new(Mutex::new(0));
        let counted = asked.clone();
        let allow = Arc::new(Mutex::new(false));
        let answer = allow.clone();
        let run = KeyCredentials::over(
            Box::new(kept.clone()),
            folder.path(),
            Some(Box::new(move || {
                *counted.lock().unwrap() += 1;
                *answer.lock().unwrap()
            })),
        );
        assert!(run.value("visa", "number").is_none(), "not confirmed");
        *allow.lock().unwrap() = true;
        assert_eq!(run.value("visa", "number").unwrap().as_str(), "4242 4242 4242 4242");
        assert_eq!(run.value("visa", "cvc").unwrap().as_str(), "123");
        assert_eq!(*asked.lock().unwrap(), 2, "asked again after a no, then once for the card");
        assert_eq!(settings.value("visa", "holder").unwrap().as_str(), "Jane Doe");
    }

    #[test]
    fn a_private_note_moves_to_the_key_vault_and_leaves_the_vault() {
        let folder = tempfile::tempdir().unwrap();
        let kept = Kept::default();
        let mut store = Store::open(folder.path(), Box::new(kept.clone()));
        assert!(store.add_note("Door code", "4711-2048", true));
        assert!(store.add_note("Hobby", "Chess", false));
        let values = KeyCredentials::over(Box::new(kept.clone()), folder.path(), None);
        assert_eq!(move_private_notes(&mut store, folder.path(), &values, 3), 1);
        let entry = keys::load(folder.path()).entries.remove(0);
        assert_eq!((entry.name.as_str(), entry.kind, entry.sites.len()), ("door_code", KeyKind::Text, 0));
        assert_eq!(values.value("door_code", "value").unwrap().as_str(), "4711-2048");
        let left: Vec<&str> = store.entries().iter().map(|entry| entry.path.as_str()).collect();
        assert_eq!(left, ["Hobby"], "the private note is gone, the open one is the Memory Vault's to move");
        assert_eq!(move_private_notes(&mut store, folder.path(), &values, 4), 0);
    }
}
