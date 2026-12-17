//! Today's open notes become memories (docs/diary-memory-keys.md §5.5): each note the person wrote, and each answer
//! kept under `Answers/`, is moved into the Memory Vault as a pinned fact (`sid_harness::memories`), so that a run reads
//! it once, among the memories, and no longer as a detail of the vault. The vault's file is copied aside first, once,
//! as a backup. A note that looks like a secret stays where it is, and a private note is the Key Vault's.

use std::path::Path;

use memory_vault::{Entry, Store};
use sid_harness::memories::{self, By, Kind, Refusal, Source};

/// The copy of the vault's file made before its notes were first moved.
pub(super) const BACKUP: &str = "vault.json.before-memories";

/// The words a note is kept as: an answer under `Answers/` says what it answers.
fn words(note: &Entry) -> String {
    match note.path.strip_prefix("Answers/") {
        Some(title) => format!("{title}: {}", note.text.trim()),
        None => note.text.trim().to_owned(),
    }
}

/// Moves the open notes of `store`, kept in `folder`, into the Memory Vault there. How many were moved.
pub(super) fn move_notes(store: &mut Store, folder: &Path, now_ms: u64) -> usize {
    let notes: Vec<Entry> = store
        .entries()
        .iter()
        .filter(|entry| entry.is_note() && !entry.private && !entry.text.trim().is_empty())
        .cloned()
        .collect();
    if notes.is_empty() {
        return 0;
    }
    store.flush();
    let backup = folder.join(BACKUP);
    if !backup.exists()
        && let Err(error) = std::fs::copy(store.path(), &backup)
    {
        eprintln!("Sid: the vault was not copied aside, so its notes stay where they are: {error}");
        return 0;
    }
    let moved = memories::change(folder, |kept| {
        notes
            .iter()
            .filter(|note| {
                let source = Source { by: By::Moved, words: note.path.clone(), ..Source::default() };
                matches!(kept.add(Kind::Fact, &words(note), "", source, now_ms), Ok(_) | Err(Refusal::Same(_)))
            })
            .map(|note| note.id.clone())
            .collect::<Vec<_>>()
    });
    let moved = match moved {
        Ok(moved) => moved,
        Err(error) => {
            eprintln!("Sid: the vault's notes could not be moved to the Memory Vault: {error}");
            return 0;
        }
    };
    for id in &moved {
        store.remove(id);
    }
    store.flush();
    moved.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct NoSecrets;

    impl memory_vault::SecretStore for NoSecrets {
        fn has(&self, _: &str) -> bool {
            false
        }
        fn get(&self, _: &str) -> Option<String> {
            None
        }
        fn set(&self, _: &str, _: &str) -> bool {
            false
        }
        fn delete(&self, _: &str) {}
    }

    #[test]
    fn open_notes_and_answers_become_pinned_facts_and_the_vault_is_copied_aside_first() {
        let folder = tempfile::tempdir().unwrap();
        let mut store = Store::open(folder.path(), Box::new(NoSecrets));
        assert!(store.add_note("Personal details", "First name: Jane\nCity: Oslo", false));
        assert!(store.add_note("Card", "4242 4242 4242 4242", false));
        assert!(store.keep_detail("Mobile phone number", "010", false).is_some());
        store.flush();
        assert_eq!(move_notes(&mut store, folder.path(), 7), 2);
        let kept = memories::load(folder.path());
        let mut texts: Vec<&str> = kept.memories.iter().map(|memory| memory.text.as_str()).collect();
        texts.sort();
        assert_eq!(texts, ["First name: Jane\nCity: Oslo", "Mobile phone number: 010"]);
        assert!(kept.memories.iter().all(|memory| memory.pinned && memory.kind == Kind::Fact && memory.source.by == By::Moved));
        let left: Vec<&str> = store.entries().iter().map(|entry| entry.path.as_str()).collect();
        assert_eq!(left, ["Card"], "a note that looks like a secret stays where it is");
        assert!(folder.path().join(BACKUP).exists());
        assert_eq!(move_notes(&mut store, folder.path(), 8), 0, "nothing is moved twice");
    }
}
