mod sync;

pub(crate) use sync::VaultSyncEdit;

use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::aead::{self, Aad, LessSafeKey, Nonce, UnboundKey};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use zeroize::Zeroizing;

use super::{Change, Record, RecordKind, Summary, keychain};

#[derive(Clone)]
pub(crate) struct Store(PathBuf);

impl Store {
    pub(crate) fn new(folder: &Path) -> Self {
        Self(folder.to_path_buf())
    }

    pub(crate) fn update(&self, change: Change) -> Result<Vec<Summary>, String> {
        if matches!(change, Change::Refresh) && !self.path().exists() {
            return Ok(Vec::new());
        }
        let mut db = self.connect()?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage)?;
        let items: i64 = tx
            .query_row("SELECT count(*) FROM records", [], |row| row.get(0))
            .map_err(storage)?;
        if items == 0 && !matches!(change, Change::Save { .. }) {
            return Ok(Vec::new());
        }
        let key = self.key(items == 0)?;
        match change {
            Change::Refresh => {}
            Change::Clear(kinds) => {
                for row in summaries(&tx, &key)?
                    .into_iter()
                    .filter(|row| kinds.contains(&row.kind))
                {
                    tx.execute("DELETE FROM records WHERE id = ?1", [&row.id])
                        .map_err(storage)?;
                }
            }
            Change::Save { id, record } => {
                let id = match id {
                    Some(id) => {
                        if read(&tx, &key, &id)?.is_none_or(|old| old.kind() != record.kind()) {
                            return Err("This entry no longer exists.".into());
                        }
                        id
                    }
                    None if matches!(
                        record.kind(),
                        RecordKind::Google | RecordKind::Mcp | RecordKind::Note
                    ) =>
                    {
                        let probe = record.summary(String::new());
                        let existing = summaries(&tx, &key)?.into_iter().find(|row| {
                            row.kind == probe.kind && row.title.eq_ignore_ascii_case(&probe.title)
                        });
                        match existing {
                            Some(row) => row.id,
                            None if items < 500 => random_id()?,
                            None => return Err("Remove an entry before adding another.".into()),
                        }
                    }
                    None if items < 500 => random_id()?,
                    None => return Err("Remove an entry before adding another.".into()),
                };
                let encrypted = encrypt(&key, &id, &record)?;
                tx.execute(
                    "INSERT INTO records(id, data) VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET data = excluded.data",
                    params![id, encrypted],
                ).map_err(storage)?;
            }
            Change::Delete { id, kind } => {
                if read(&tx, &key, &id)?.is_some_and(|record| record.kind() == kind) {
                    tx.execute("DELETE FROM records WHERE id = ?1", [&id])
                        .map_err(storage)?;
                }
            }
        }
        let summary = summaries(&tx, &key)?;
        tx.commit().map_err(storage)?;
        Ok(summary)
    }

    pub(crate) fn notes(&self) -> Result<Vec<(String, browser_core::AgentNote)>, String> {
        if !self.path().exists() {
            return Ok(Vec::new());
        }
        let db = self.connect()?;
        let items: i64 = db
            .query_row("SELECT count(*) FROM records", [], |row| row.get(0))
            .map_err(storage)?;
        if items == 0 {
            return Ok(Vec::new());
        }
        let key = self.key(false)?;
        let mut statement = db
            .prepare("SELECT id, data FROM records ORDER BY rowid DESC")
            .map_err(storage)?;
        let rows = statement
            .query_map([], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
            })
            .map_err(storage)?;
        let mut notes = Vec::new();
        let mut bytes = 0;
        for row in rows {
            let (id, data) = row.map_err(storage)?;
            if let Record::Note(note) = decrypt(&key, &id, &data)? {
                bytes += note.text.len();
                if bytes > 60_000 {
                    break;
                }
                notes.push((id, note));
            }
        }
        Ok(notes)
    }

    pub(crate) fn summaries(&self) -> Result<Vec<Summary>, String> {
        if !self.path().exists() {
            return Ok(Vec::new());
        }
        let db = self.connect()?;
        let any = db
            .query_row("SELECT EXISTS(SELECT 1 FROM records)", [], |row| row.get(0))
            .map_err(storage)?;
        if any {
            summaries(&db, &self.key(false)?)
        } else {
            Ok(Vec::new())
        }
    }

    pub(crate) fn entry(&self, id: &str) -> Result<Option<Record>, String> {
        if !self.path().exists() {
            return Ok(None);
        }
        read(&self.connect()?, &self.key(false)?, id)
    }

    fn connect(&self) -> Result<Connection, String> {
        let db = Connection::open(self.path()).map_err(storage)?;
        db.busy_timeout(Duration::from_secs(10)).map_err(storage)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS records (id TEXT PRIMARY KEY, data BLOB NOT NULL);",
        )
        .map_err(storage)?;
        Ok(db)
    }

    fn path(&self) -> PathBuf {
        self.0.join("private-data.sqlite3")
    }

    fn key(&self, create: bool) -> Result<LessSafeKey, String> {
        let key = keychain::load(&self.0, create)?;
        let key = UnboundKey::new(&aead::AES_256_GCM, key.as_slice())
            .map_err(|_| "Could not open the profile encryption key.")?;
        Ok(LessSafeKey::new(key))
    }
}

fn summaries(db: &Connection, key: &LessSafeKey) -> Result<Vec<Summary>, String> {
    let mut statement = db
        .prepare("SELECT id, data FROM records ORDER BY rowid DESC")
        .map_err(storage)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
        })
        .map_err(storage)?;
    let mut records = Vec::new();
    for row in rows {
        let (id, data) = row.map_err(storage)?;
        records.push((id.clone(), decrypt(key, &id, &data)?));
    }
    let logins: Vec<(String, &str)> = records
        .iter()
        .filter_map(|(id, record)| match record {
            Record::Login(login) => Some((id.clone(), login.password.as_str())),
            _ => None,
        })
        .collect();
    let mut warnings = super::password_health::warnings(&logins);
    Ok(records
        .iter()
        .map(|(id, record)| {
            let mut summary = record.summary(id.clone());
            if summary.warning.is_none() {
                summary.warning = warnings.remove(id);
            }
            summary
        })
        .collect())
}

fn read(db: &Connection, key: &LessSafeKey, id: &str) -> Result<Option<Record>, String> {
    let data = db
        .query_row("SELECT data FROM records WHERE id = ?1", [id], |row| {
            row.get::<_, Vec<u8>>(0)
        })
        .optional()
        .map_err(storage)?;
    data.map(|data| decrypt(key, id, &data)).transpose()
}

fn encrypt(key: &LessSafeKey, id: &str, record: &Record) -> Result<Vec<u8>, String> {
    let mut nonce = [0; 12];
    getrandom::fill(&mut nonce).map_err(|_| "Could not generate an encryption nonce.")?;
    let mut bytes =
        Zeroizing::new(serde_json::to_vec(record).map_err(|_| "Could not encode this entry.")?);
    key.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(nonce),
        Aad::from(id),
        &mut *bytes,
    )
    .map_err(|_| "Could not encrypt this entry.")?;
    Ok([&nonce, bytes.as_slice()].concat())
}

fn decrypt(key: &LessSafeKey, id: &str, data: &[u8]) -> Result<Record, String> {
    let (nonce, data) = data
        .split_first_chunk::<12>()
        .ok_or("This entry has invalid encrypted data.")?;
    let mut bytes = Zeroizing::new(data.to_vec());
    let plaintext = key
        .open_in_place(
            Nonce::assume_unique_for_key(*nonce),
            Aad::from(id),
            &mut bytes,
        )
        .map_err(|_| "This entry could not be decrypted.")?;
    serde_json::from_slice(plaintext).map_err(|_| "This entry has an unsupported format.".into())
}

fn random_id() -> Result<String, String> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).map_err(|_| "Could not generate a record ID.")?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn storage(error: rusqlite::Error) -> String {
    format!("Could not access Sid’s private data store ({error}).")
}
