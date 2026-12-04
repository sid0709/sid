use std::{
    fs,
    io::{self, Write as _},
    path::{Path, PathBuf},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde_json::Value;

use crate::{
    book::Book,
    entry::{self, Document, whole},
    legacy,
    names::random_id,
};

use super::Store;

/// How long typing in a memo may wait before it is written.
pub(super) const SAVE_AFTER: Duration = Duration::from_millis(400);

impl Store {
    pub(super) fn load(&mut self) {
        let Ok(data) = fs::read(self.path()) else {
            return;
        };
        let object = match serde_json::from_slice::<Value>(&data) {
            Ok(Value::Object(object)) => object,
            _ => return self.set_aside("is not JSON"),
        };
        let version = object.get("version").and_then(whole).unwrap_or(1);
        if version > entry::VERSION {
            self.blocked = Some("vault.json is from a newer version of Sid".to_owned());
            self.say("vault.json was written by a newer version of Sid, so this one does not change it. Update Sid to use the vault.");
        } else if version == entry::VERSION || object.contains_key("entries") {
            match Document::decode(&object) {
                Some(document) => self.take(&data, &document),
                None => self.set_aside("could not be read"),
            }
        } else {
            self.migrate(&data, &object);
        }
    }

    fn take(&mut self, data: &[u8], document: &Document) {
        let (repaired, dropped) = Book::repaired(&document.entries);
        let lost = document.unreadable + dropped;
        if lost > 0 {
            // What cannot be read is kept as it is, aside, before the file is written again.
            let name = format!("vault.json.unreadable-{}", seconds_now());
            let _ = fs::write(self.directory.join(&name), data);
            self.say(format!(
                "{lost} entries of vault.json could not be read and were left out. The file as it was is kept as {name}."
            ));
            self.dirty = true;
        } else if repaired.entries() != document.entries {
            self.dirty = true;
        }
        self.book = repaired;
    }

    /// What cannot be read is kept as it is, aside, never written over, and the vault starts empty.
    fn set_aside(&mut self, why: &str) {
        let name = format!("vault.json.unreadable-{}", seconds_now());
        let _ = fs::rename(self.path(), self.directory.join(&name));
        self.say(format!(
            "vault.json {why}. It was kept as {name}, and the vault starts empty."
        ));
    }

    /// Moves a vault of version 1 into this one, once. The old file is copied to
    /// `vault.v1.json.bak` first and nothing of it is deleted; if anything fails, the old file
    /// stays as it is (a run still reads it) and is tried again next time.
    fn migrate(&mut self, data: &[u8], object: &serde_json::Map<String, Value>) {
        match self.moved(data, object) {
            Ok(notices) => {
                let mut lines = vec![format!(
                    "Your earlier vault was moved into the Memory Vault: {} notes and {} files. The old file is kept as vault.v1.json.bak, and the old résumés are still in the resumes folder.",
                    self.book.note_count(),
                    self.book.file_count()
                )];
                lines.extend(notices);
                self.say(lines.join("\n"));
            }
            Err(why) => {
                self.book = Book::default();
                self.blocked = Some("the earlier vault could not be moved".to_owned());
                self.say(format!(
                    "Your earlier vault could not be moved into the Memory Vault ({why}). It is left as it was and the agent still reads it; Sid tries again next time it starts."
                ));
            }
        }
    }

    fn moved(
        &mut self,
        data: &[u8],
        object: &serde_json::Map<String, Value>,
    ) -> Result<Vec<String>, String> {
        let old = legacy::Vault::decode(object)
            .ok_or("The data couldn’t be read because it isn’t in the correct format.")?;
        write_atomic(&self.directory.join("vault.v1.json.bak"), data)
            .map_err(|error| error.to_string())?;
        let secrets = &self.secrets;
        let outcome = legacy::migrate(&old, &self.directory, &self.disk(), &|key| secrets.has(key))
            .map_err(|error| error.to_string())?;
        for (from, to) in &outcome.keychain_moves {
            if let Some(value) = self.secrets.get(from)
                && self.secrets.set(to, &value)
            {
                self.secrets.delete(from);
            }
        }
        self.book = Book::repaired(&outcome.entries).0;
        self.write().map_err(|error| error.to_string())?;
        Ok(outcome.notices)
    }

    // Writing the file.

    fn write(&self) -> io::Result<()> {
        fs::create_dir_all(&self.directory)?;
        write_atomic(&self.path(), entry::encode(self.book.entries()).as_bytes())
    }

    /// A change was made. A structural one is written at once; typing in a memo is written a
    /// moment later, so that it costs one write.
    pub(super) fn changed(&mut self, soon: bool) {
        self.dirty = true;
        self.touch();
        if soon {
            self.save_due = Some(Instant::now() + SAVE_AFTER);
        } else {
            self.flush();
        }
    }

    /// Whether everything in the vault is in its file.
    pub fn is_saved(&self) -> bool {
        !self.dirty && self.blocked.is_none()
    }

    /// Writes the file now if anything changed since it was last written.
    pub fn flush(&mut self) {
        self.save_due = None;
        if !self.dirty {
            return;
        }
        if let Some(reason) = &self.blocked {
            let notice = format!("What you change in the vault is not saved: {reason}.");
            self.dirty = false;
            self.say(notice);
            return;
        }
        match self.write() {
            Ok(()) => self.dirty = false,
            Err(error) => self.say(format!("The vault could not be saved: {error}")),
        }
    }
}

fn seconds_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or_default()
}

/// Writes the file beside its place and renames it over, readable by its owner only.
fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let mut beside = path.as_os_str().to_owned();
    beside.push(format!(".{}.tmp", random_id("", 8)));
    let beside = PathBuf::from(beside);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let written = options
        .open(&beside)
        .and_then(|mut file| file.write_all(data).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&beside, path));
    if written.is_err() {
        let _ = fs::remove_file(&beside);
    }
    written
}
