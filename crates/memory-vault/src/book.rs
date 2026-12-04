//! The entries of the vault, and the rules for changing them: ids and paths stay unique (a path
//! whatever its case), at most one file is starred, and a private note keeps no words.

use std::collections::{HashMap, HashSet};

use crate::{
    entry::{Entry, Kind},
    import::ImportEvent,
    names::{
        clean_path, is_inside, is_valid_id, is_valid_key, is_valid_path, name_of, normalized_memo,
        random_id, slug, typed_memo, unique_name, unique_path,
    },
    text::key,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    entries: Vec<Entry>,
}

/// What bringing the entries of another vault into this one comes to, worked out before anything
/// is touched.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct MergePlan {
    /// The entries to add, in the other vault's order.
    pub additions: Vec<Entry>,
    /// The paths that are here already, the same.
    pub same: Vec<String>,
    /// The paths this vault has something else under: it keeps its own.
    pub clashes: Vec<String>,
}

impl Book {
    pub fn new(entries: Vec<Entry>) -> Self {
        Self { entries }
    }

    /// The entries as they should be kept: those that cannot be read for a run, or that repeat an
    /// id or a path, are dropped (and counted); one star at most.
    pub fn repaired(entries: &[Entry]) -> (Self, usize) {
        let mut kept = Vec::new();
        let mut ids = HashSet::new();
        let mut paths = HashSet::new();
        let mut starred = false;
        for entry in entries {
            let valid = if entry.is_private_note() {
                is_valid_key(&entry.id)
            } else {
                is_valid_id(&entry.id)
            };
            if !valid
                || !is_valid_path(&entry.path)
                || ids.contains(&entry.id)
                || paths.contains(&key(&entry.path))
            {
                continue;
            }
            let mut entry = entry.clone();
            ids.insert(entry.id.clone());
            paths.insert(key(&entry.path));
            match entry.kind {
                Kind::Note => {
                    entry.star = false;
                    entry.lock = false;
                    if entry.private {
                        entry.text.clear();
                    }
                }
                Kind::File => {
                    entry.private = false;
                    entry.text.clear();
                    entry.star &= !starred;
                    starred |= entry.star;
                    entry.memo = typed_memo(&entry.memo);
                }
            }
            kept.push(entry);
        }
        let dropped = entries.len() - kept.len();
        (Self::new(kept), dropped)
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    pub fn file_count(&self) -> usize {
        self.entries.iter().filter(|entry| entry.is_file()).count()
    }

    pub fn note_count(&self) -> usize {
        self.entries.len() - self.file_count()
    }

    fn ids(&self) -> HashSet<String> {
        self.entries.iter().map(|entry| entry.id.clone()).collect()
    }

    pub fn path_keys(&self) -> HashSet<String> {
        self.entries.iter().map(|entry| key(&entry.path)).collect()
    }

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.id == id)
    }

    pub fn entry_at(&self, path: &str) -> Option<&Entry> {
        self.position_of(path).map(|at| &self.entries[at])
    }

    fn position(&self, id: &str) -> Option<usize> {
        self.entries.iter().position(|entry| entry.id == id)
    }

    fn position_of(&self, path: &str) -> Option<usize> {
        let wanted = key(path);
        self.entries
            .iter()
            .position(|entry| key(&entry.path) == wanted)
    }

    fn fresh_id(&self, prefix: &str, digits: usize) -> String {
        let taken = self.ids();
        loop {
            let id = random_id(prefix, digits);
            if !taken.contains(&id) {
                return id;
            }
        }
    }

    /// Adds a note under `name` (made into a valid path and, if it is taken, numbered). A private
    /// note's id is `wanted` when it is given and can be one, else its name as letters, digits and
    /// underscores: that is its keychain account and the key the model names it by. Nothing when
    /// the name leaves no path.
    pub fn add_note(
        &mut self,
        name: &str,
        text: &str,
        private: bool,
        wanted: Option<&str>,
    ) -> Option<Entry> {
        let cleaned = clean_path(name)?;
        let path = unique_path(&cleaned, &self.path_keys());
        let id = if private {
            let base = match wanted.filter(|wanted| is_valid_key(wanted)) {
                Some(wanted) => wanted.to_owned(),
                None => slug(name_of(&path), '_', "private", 48),
            };
            unique_name(&base, &self.ids(), "_")
        } else {
            self.fresh_id("n", 8)
        };
        let note = Entry::note(&id, &path, text, private);
        self.entries.push(note.clone());
        Some(note)
    }

    /// Renames a note and/or changes its words (a private note's words are not kept here). Says
    /// whether the name could be used.
    pub fn update_note(&mut self, id: &str, name: &str, text: Option<&str>) -> bool {
        let Some(at) = self.position(id).filter(|at| self.entries[*at].is_note()) else {
            return false;
        };
        let Some(cleaned) = clean_path(name) else {
            return false;
        };
        let mut taken = self.path_keys();
        taken.remove(&key(&self.entries[at].path));
        let entry = &mut self.entries[at];
        entry.path = unique_path(&cleaned, &taken);
        if let Some(text) = text.filter(|_| !entry.private) {
            text.clone_into(&mut entry.text);
        }
        true
    }

    /// Adds a file whose copy is already in place at `path`, a path that is not taken.
    pub fn add_file(
        &mut self,
        path: &str,
        sha256: &str,
        memo: &str,
        star: bool,
        lock: bool,
        analyzed: bool,
    ) -> Option<Entry> {
        if !is_valid_path(path) || self.position_of(path).is_some() {
            return None;
        }
        if star {
            self.entries.iter_mut().for_each(|entry| entry.star = false);
        }
        let mut file = Entry::file(&self.fresh_id("f", 6), path, sha256);
        file.memo = typed_memo(memo);
        file.star = star;
        file.lock = lock;
        file.analyzed = analyzed && !normalized_memo(&file.memo).is_empty();
        self.entries.push(file.clone());
        Some(file)
    }

    fn file_mut(&mut self, id: &str) -> Option<&mut Entry> {
        self.entries
            .iter_mut()
            .find(|entry| entry.id == id && entry.is_file())
    }

    /// The memo as it is typed (one line, at most 200 characters).
    pub fn set_memo(&mut self, id: &str, memo: &str) {
        if let Some(file) = self.file_mut(id) {
            let typed = typed_memo(memo);
            if typed != file.memo {
                file.memo = typed;
                file.analyzed = false;
            }
        }
    }

    /// Fills the memos of files that have none. A memo the person wrote is never written over, and
    /// a locked file is left alone. Gives how many were filled.
    pub fn fill_empty_memos(&mut self, memos: &HashMap<String, String>) -> usize {
        let mut filled = 0;
        for (id, memo) in memos {
            let Some(file) = self.file_mut(id) else {
                continue;
            };
            let clean = normalized_memo(memo);
            if file.lock || !normalized_memo(&file.memo).is_empty() || clean.is_empty() {
                continue;
            }
            file.memo = clean;
            file.analyzed = true;
            filled += 1;
        }
        filled
    }

    /// Sets the memo whatever it was: "analyze again" is the person's own word.
    pub fn replace_memo(&mut self, id: &str, memo: &str) {
        if let Some(file) = self.file_mut(id) {
            file.memo = normalized_memo(memo);
            file.analyzed = !file.memo.is_empty();
        }
    }

    /// How many files under a folder (its path key) have a memo that Analyze wrote.
    pub fn analyzed_under(&self, folder: &str) -> usize {
        self.entries
            .iter()
            .filter(|entry| entry.is_file() && entry.analyzed && is_inside(&entry.path, folder))
            .count()
    }

    /// Stars a file, and takes the star from the one that had it; or takes it away.
    pub fn toggle_star(&mut self, id: &str) {
        let Some(on) = self.file_mut(id).map(|file| !file.star) else {
            return;
        };
        self.entries.iter_mut().for_each(|entry| entry.star = false);
        if let Some(file) = self.file_mut(id) {
            file.star = on;
        }
    }

    pub fn toggle_lock(&mut self, id: &str) {
        if let Some(file) = self.file_mut(id) {
            file.lock = !file.lock;
        }
    }

    pub fn remove(&mut self, id: &str) -> Option<Entry> {
        self.position(id).map(|at| self.entries.remove(at))
    }

    /// Removes everything inside a folder (its path key). Gives what went.
    pub fn remove_folder(&mut self, folder: &str) -> Vec<Entry> {
        let (gone, kept) = std::mem::take(&mut self.entries)
            .into_iter()
            .partition(|entry| is_inside(&entry.path, folder));
        self.entries = kept;
        gone
    }

    /// Puts what an import found into the book. A file already there keeps its memo, star and lock
    /// and has its content updated; a text file becomes a note. Gives how many it could not place
    /// (a path that is a private note's, a note where a file is).
    pub fn apply(&mut self, events: &[ImportEvent]) -> usize {
        events
            .iter()
            .filter(|event| match event {
                ImportEvent::File { path, sha256, .. } => !self.place_file(path, sha256),
                ImportEvent::Note { path, text } => !self.place_note(path, text),
                _ => false,
            })
            .count()
    }

    fn place_file(&mut self, path: &str, sha256: &str) -> bool {
        if !is_valid_path(path) {
            return false;
        }
        match self.position_of(path) {
            Some(at) if self.entries[at].is_file() => {
                sha256.clone_into(&mut self.entries[at].sha256);
            }
            Some(at) if self.entries[at].private => return false,
            Some(at) => {
                self.entries[at] = Entry::file(&self.fresh_id("f", 6), path, sha256);
            }
            None => {
                let file = Entry::file(&self.fresh_id("f", 6), path, sha256);
                self.entries.push(file);
            }
        }
        true
    }

    fn place_note(&mut self, path: &str, text: &str) -> bool {
        if !is_valid_path(path) {
            return false;
        }
        match self.position_of(path) {
            Some(at) => {
                let entry = &mut self.entries[at];
                if !entry.is_note() || entry.private {
                    return false;
                }
                text.clone_into(&mut entry.text);
            }
            None => {
                let note = Entry::note(&self.fresh_id("n", 8), path, text, false);
                self.entries.push(note);
            }
        }
        true
    }

    /// What bringing in another vault's entries would do: an entry under a name this book has
    /// nothing under is an addition; one with the same words or the same file under its name is
    /// already here; any other is a clash. Private notes are never "the same": their words are in
    /// the keychain, where a book does not look.
    pub fn plan_merging(&self, others: &[Entry]) -> MergePlan {
        let mut plan = MergePlan::default();
        for other in others {
            let Some(mine) = self.entry_at(&other.path) else {
                plan.additions.push(other.clone());
                continue;
            };
            let alike = match (mine.kind, other.kind) {
                (Kind::File, Kind::File) => !mine.sha256.is_empty() && mine.sha256 == other.sha256,
                (Kind::Note, Kind::Note) => {
                    !mine.private && !other.private && mine.text == other.text
                }
                _ => false,
            };
            if alike {
                plan.same.push(other.path.clone());
            } else {
                plan.clashes.push(other.path.clone());
            }
        }
        plan
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::import::Status;

    #[test]
    fn ids_and_paths_stay_unique_and_one_file_is_starred() {
        let mut book = Book::default();
        let first = book.add_note("Private/Key", "secret", true, None).unwrap();
        assert_eq!((first.id.as_str(), first.text.as_str()), ("key", ""));
        let second = book.add_note("private/KEY", "x", true, None).unwrap();
        assert_eq!(
            (second.id.as_str(), second.path.as_str()),
            ("key_2", "private/KEY 2")
        );
        let kept = book.add_note("A", "x", true, Some("bad-id")).unwrap();
        assert_eq!(kept.id, "a");
        let open = book.add_note("Open", "words", false, None).unwrap();
        assert!(open.id.starts_with('n') && open.id.len() == 9);
        let a = book.add_file("a.pdf", "1", "", true, false, false).unwrap();
        let b = book
            .add_file("b.pdf", "2", " m ", true, false, true)
            .unwrap();
        assert!(
            book.add_file("B.PDF", "3", "", false, false, false)
                .is_none()
        );
        assert!(!book.entry(&a.id).unwrap().star && book.entry(&b.id).unwrap().star);
        book.toggle_star(&a.id);
        assert!(book.entry(&a.id).unwrap().star && !book.entry(&b.id).unwrap().star);
        book.toggle_star(&a.id);
        assert!(book.entries().iter().all(|entry| !entry.star));
    }

    #[test]
    fn analyze_never_writes_over_a_memo_the_person_wrote() {
        let mut book = Book::default();
        let a = book
            .add_file("D/a.pdf", "1", "mine", false, false, false)
            .unwrap();
        let b = book
            .add_file("D/b.pdf", "2", "", false, false, false)
            .unwrap();
        let c = book
            .add_file("D/c.pdf", "3", "", false, true, false)
            .unwrap();
        let memos = [&a, &b, &c]
            .iter()
            .map(|f| (f.id.clone(), "written".to_string()))
            .collect();
        assert_eq!(book.fill_empty_memos(&memos), 1);
        assert_eq!(book.entry(&a.id).unwrap().memo, "mine");
        assert!(book.entry(&b.id).unwrap().analyzed);
        assert_eq!(book.analyzed_under("d"), 1);
        book.set_memo(&b.id, "written ");
        assert!(
            !book.entry(&b.id).unwrap().analyzed,
            "typing clears the mark"
        );
        book.replace_memo(&a.id, "  again  ");
        assert_eq!(book.entry(&a.id).unwrap().memo, "again");
        assert_eq!(book.remove_folder("d").len(), 3);
    }

    #[test]
    fn an_import_keeps_what_the_person_set_and_refuses_what_it_cannot_place() {
        let mut book = Book::default();
        let file = book
            .add_file("a.pdf", "1", "memo", true, true, false)
            .unwrap();
        book.add_note("secret.txt", "v", true, None).unwrap();
        let note = book.add_note("n.txt", "old", false, None).unwrap();
        let refused = book.apply(&[
            ImportEvent::File {
                path: "A.pdf".into(),
                sha256: "2".into(),
                status: Status::Replaced,
            },
            ImportEvent::File {
                path: "secret.txt".into(),
                sha256: "3".into(),
                status: Status::New,
            },
            ImportEvent::Note {
                path: "N.txt".into(),
                text: "new".into(),
            },
            ImportEvent::Note {
                path: "a.pdf".into(),
                text: "x".into(),
            },
        ]);
        assert_eq!(refused, 2);
        let kept = book.entry(&file.id).unwrap();
        assert_eq!(
            (
                kept.sha256.as_str(),
                kept.memo.as_str(),
                kept.star,
                kept.lock
            ),
            ("2", "memo", true, true)
        );
        assert_eq!(book.entry(&note.id).unwrap().text, "new");
        assert_eq!(book.entries().len(), 3);
    }

    #[test]
    fn merging_another_vault_adds_what_is_new_and_names_clashes() {
        let mut book = Book::default();
        book.add_note("Same", "words", false, None).unwrap();
        book.add_note("Other", "mine", false, None).unwrap();
        book.add_file("f.pdf", "9", "", false, false, false)
            .unwrap();
        book.add_note("P", "", true, None).unwrap();
        let others = vec![
            Entry::note("n1", "same", "words", false),
            Entry::note("n2", "Other", "theirs", false),
            Entry::file("f1", "f.pdf", "9"),
            Entry::note("p", "P", "", true),
            Entry::note("n3", "New", "x", false),
        ];
        let plan = book.plan_merging(&others);
        assert_eq!(plan.additions.len(), 1);
        assert_eq!(plan.same, ["same", "f.pdf"]);
        assert_eq!(plan.clashes, ["Other", "P"]);
    }
}
