//! What an earlier Sid kept in its vault, moved into the Memory Vault once for each profile: the
//! notes in the profile's encrypted private data and, older still, those in its settings. Notes
//! that were shared with the agent come as open notes; the others as private notes, which the
//! agent never reads. The old records stay where they are.

use std::{fs, path::Path};

use browser_core::{AgentNote, Profile};
use memory_vault::{Store, names::clean_path};

use crate::private_data;

/// The file that says this profile's earlier notes have been moved.
const MOVED: &str = "vault-notes-moved";

pub(super) struct Earlier {
    /// Whether the earlier vault was shared with the agent.
    shared: bool,
    notes: Vec<AgentNote>,
}

pub(super) fn waiting(folder: &Path) -> bool {
    !folder.join(MOVED).exists()
}

/// Reads what the earlier vault of a profile kept. It decrypts private data, so it runs off the
/// main thread.
pub(super) fn read(folder: &Path) -> Result<Earlier, String> {
    let profile = Profile::load(&folder.join("browser.json"))
        .map_err(|error| format!("The profile's settings could not be read ({error})."))?
        .unwrap_or_default();
    let agent = profile.preferences.agent;
    let mut notes = agent.notes;
    notes.extend(
        private_data::Store::new(folder)
            .notes()?
            .into_iter()
            .map(|(_, note)| note),
    );
    Ok(Earlier {
        shared: agent.share_vault,
        notes,
    })
}

/// Puts the earlier notes into the vault and says so. What could not be kept is tried again at
/// the next start; what is there already is not added twice.
pub(super) fn apply(store: &mut Store, folder: &Path, earlier: &Earlier) {
    let private = !earlier.shared;
    let mut moved = 0;
    let mut whole = true;
    for note in &earlier.notes {
        if note.text.trim().is_empty() {
            continue;
        }
        let name = if clean_path(&note.title).is_some() {
            note.title.as_str()
        } else {
            "Note"
        };
        if kept(store, name, &note.text, private) {
            continue;
        }
        if store.add_note(name, &note.text, private) {
            moved += 1;
        } else {
            whole = false;
        }
    }
    store.flush();
    if moved > 0 {
        let notes = format!("{moved} note{}", if moved == 1 { "" } else { "s" });
        store.say(if private {
            format!("{notes} of your earlier vault moved into the Memory Vault as private notes, since sharing them with the agent was off: it never reads them, and asks you before it types one.")
        } else {
            format!("{notes} of your earlier vault moved into the Memory Vault. The agent reads their words, as before.")
        });
    }
    if whole
        && store.is_saved()
        && let Err(error) = fs::write(folder.join(MOVED), "")
    {
        eprintln!("Sid: could not mark the earlier vault as moved: {error}");
    }
}

fn kept(store: &Store, name: &str, text: &str, private: bool) -> bool {
    clean_path(name)
        .and_then(|path| store.book().entry_at(&path))
        .is_some_and(|entry| {
            entry.is_note()
                && entry.private == private
                && if private {
                    store.has_secret(&entry.id)
                } else {
                    entry.text == text
                }
        })
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        sync::{Arc, Mutex},
    };

    use memory_vault::SecretStore;

    use super::*;

    #[derive(Clone, Default)]
    struct Secrets(Arc<Mutex<HashMap<String, String>>>);

    impl SecretStore for Secrets {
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

    fn earlier(shared: bool) -> Earlier {
        let note = |title: &str, text: &str| AgentNote {
            title: title.into(),
            text: text.into(),
        };
        Earlier {
            shared,
            notes: vec![note("About me", "I write Rust."), note("///", "Kept")],
        }
    }

    #[test]
    fn shared_notes_move_as_open_notes_once() {
        let folder = tempfile::tempdir().unwrap();
        let secrets = Secrets::default();
        let mut store = Store::open(folder.path(), Box::new(secrets.clone()));
        apply(&mut store, folder.path(), &earlier(true));
        apply(&mut store, folder.path(), &earlier(true));
        let notes: Vec<_> = store
            .entries()
            .iter()
            .map(|entry| (entry.path.as_str(), entry.text.as_str(), entry.private))
            .collect();
        assert_eq!(
            notes,
            [
                ("About me", "I write Rust.", false),
                ("Note", "Kept", false)
            ]
        );
        assert!(store.notice().starts_with("2 notes of your earlier vault"));
        assert!(!waiting(folder.path()));
    }

    #[test]
    fn notes_that_were_not_shared_stay_unread() {
        let folder = tempfile::tempdir().unwrap();
        let secrets = Secrets::default();
        let mut store = Store::open(folder.path(), Box::new(secrets.clone()));
        apply(&mut store, folder.path(), &earlier(false));
        assert!(
            store
                .entries()
                .iter()
                .all(|entry| entry.private && entry.text.is_empty())
        );
        assert_eq!(secrets.get("about_me").as_deref(), Some("I write Rust."));
        let written = std::fs::read_to_string(store.path()).unwrap();
        assert!(!written.contains("I write Rust."), "{written}");
    }
}
