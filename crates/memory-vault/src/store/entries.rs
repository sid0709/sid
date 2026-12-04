use std::collections::BTreeMap;

use unicode_segmentation::UnicodeSegmentation as _;

use crate::{entry::Entry, names::clean_path};

use super::Store;

/// The most characters of a note.
const LONGEST_NOTE: usize = 100_000;
pub(super) const NO_PATH: &str =
    "That name leaves no path to keep the note under. Use letters or digits.";
pub(super) const NOT_KEPT: &str = "The Keychain would not keep that value.";

impl Store {
    /// Adds a note. A private note's words go to the keychain at once and are not kept here.
    /// Says whether it was added.
    pub fn add_note(&mut self, name: &str, text: &str, private: bool) -> bool {
        let body = prefix(text, LONGEST_NOTE);
        if private && body.trim().is_empty() {
            return false;
        }
        let Some(note) = self.book.add_note(name, body, private, None) else {
            self.say(NO_PATH);
            return false;
        };
        if private {
            if !self.secrets.set(&note.id, body) {
                self.book.remove(&note.id);
                self.say(NOT_KEPT);
                return false;
            }
            self.stored_secrets.insert(note.id);
        }
        if body.len() < text.len() {
            self.say("The note was cut at 100,000 characters.");
        }
        self.changed(false);
        true
    }

    /// Renames a note and changes its words; for a private note `text` is its new value, and
    /// nothing in it keeps the old one. Says whether it was saved.
    pub fn update_note(&mut self, id: &str, name: &str, text: Option<&str>) -> bool {
        let Some(note) = self.book.entry(id).filter(|entry| entry.is_note()) else {
            return false;
        };
        if note.private {
            if let Some(text) = text.filter(|text| !text.is_empty()) {
                if !self.secrets.set(id, text) {
                    self.say(NOT_KEPT);
                    return false;
                }
                self.stored_secrets.insert(id.to_owned());
                self.touch();
            }
            if !self.book.update_note(id, name, None) {
                return false;
            }
        } else if !self
            .book
            .update_note(id, name, text.map(|text| prefix(text, LONGEST_NOTE)))
        {
            self.say(NO_PATH);
            return false;
        }
        self.changed(false);
        true
    }

    // Files.

    /// What is typed in a file's memo. Written a moment later.
    pub fn set_memo(&mut self, id: &str, memo: &str) {
        self.book.set_memo(id, memo);
        self.changed(true);
    }

    pub fn toggle_star(&mut self, id: &str) {
        self.book.toggle_star(id);
        self.changed(false);
    }

    pub fn toggle_lock(&mut self, id: &str) {
        self.book.toggle_lock(id);
        self.changed(false);
    }

    // Removing.

    /// Takes an entry out of the vault: a file's copy is deleted from the vault's folder (the
    /// person's own file where it came from is not touched), a private note's words from the
    /// keychain.
    pub fn remove(&mut self, id: &str) {
        if let Some(gone) = self.book.remove(id) {
            self.discard(&gone);
            self.changed(false);
        }
    }

    /// Takes out everything in a folder (`key` is its path key).
    pub fn remove_folder(&mut self, key: &str) {
        let gone = self.book.remove_folder(key);
        for entry in &gone {
            self.discard(entry);
        }
        if !gone.is_empty() {
            self.changed(false);
        }
    }

    fn discard(&mut self, entry: &Entry) {
        if entry.is_file() {
            self.disk().remove(&entry.path);
        } else if entry.private {
            self.secrets.delete(&entry.id);
            self.stored_secrets.remove(&entry.id);
        }
    }

    // Secrets.

    pub(super) fn refresh_secrets(&mut self) {
        self.stored_secrets = self
            .book
            .entries()
            .iter()
            .filter(|entry| entry.is_private_note() && self.secrets.has(&entry.id))
            .map(|entry| entry.id.clone())
            .collect();
    }

    /// What a run is handed when it starts: the keychain's words of every private note that has
    /// some. They go into the run's memory and nowhere else.
    pub fn allowed_secrets(&self) -> BTreeMap<String, String> {
        self.book
            .entries()
            .iter()
            .filter(|entry| entry.is_private_note())
            .filter_map(|entry| {
                let value = self
                    .secrets
                    .get(&entry.id)
                    .filter(|value| !value.is_empty())?;
                Some((entry.id.clone(), value))
            })
            .collect()
    }

    // Details and answers a run gave or proposed.

    /// Keeps a detail the person gave a run in answer to its question, under `Answers/<title>`:
    /// an open note, which every later run reads whole, or a private note, its words in the
    /// keychain, which a run types by its key without reading it. The same detail answered again
    /// is changed where it is kept, not kept twice. Nothing when it could not be kept.
    pub fn keep_detail(&mut self, title: &str, text: &str, private: bool) -> Option<Entry> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let name = answer_name(title);
        let same = clean_path(&name)
            .and_then(|path| self.book.entry_at(&path))
            .filter(|entry| entry.is_note() && entry.private == private)
            .cloned();
        if let Some(same) = same {
            if private {
                if !self.secrets.set(&same.id, text) {
                    self.say(NOT_KEPT);
                    return None;
                }
                self.stored_secrets.insert(same.id.clone());
            } else if same.text != text && !self.book.update_note(&same.id, &same.path, Some(text))
            {
                return None;
            }
            self.changed(false);
            return self.book.entry(&same.id).cloned();
        }
        let note = self.book.add_note(&name, text, private, None)?;
        if private {
            if !self.secrets.set(&note.id, text) {
                self.book.remove(&note.id);
                self.say(NOT_KEPT);
                return None;
            }
            self.stored_secrets.insert(note.id.clone());
        }
        self.changed(false);
        Some(note)
    }

    /// Keeps an answer the person approved, as a note under `Answers/`, and writes it at once. The
    /// same answer under the same title is not kept twice. Gives its id.
    pub fn add_answer(&mut self, title: &str, text: &str) -> Option<String> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let name = answer_name(title);
        if let Some(same) = clean_path(&name)
            .and_then(|path| self.book.entry_at(&path))
            .filter(|entry| entry.is_note() && !entry.private && entry.text == text)
        {
            return Some(same.id.clone());
        }
        let note = self.book.add_note(&name, text, false, None)?;
        self.changed(false);
        Some(note.id)
    }

    /// Takes every private note's words out of the keychain, for a vault whose profile was
    /// deleted. Nothing is written to the folder again.
    pub fn erase_secrets(&mut self) {
        for entry in self
            .book
            .entries()
            .iter()
            .filter(|entry| entry.is_private_note())
        {
            self.secrets.delete(&entry.id);
        }
        self.stored_secrets.clear();
        self.save_due = None;
        self.dirty = false;
        self.blocked = Some("its profile was deleted".to_owned());
        self.touch();
    }
}

fn answer_name(title: &str) -> String {
    let title = title.trim();
    format!(
        "Answers/{}",
        if title.is_empty() { "Answer" } else { title }
    )
}

/// The first `count` characters, as the person counts them.
fn prefix(text: &str, count: usize) -> &str {
    text.grapheme_indices(true)
        .nth(count)
        .map_or(text, |(at, _)| &text[..at])
}
