//! Transactional access for opted-in synced logins and addresses. A card or connected app
//! cannot be supplied to either operation.

use std::collections::BTreeSet;

use rusqlite::{Connection, TransactionBehavior, params};
use zeroize::Zeroizing;

use crate::private_data::{Record, RecordKind};

use super::{Store, decrypt, encrypt, random_id, storage};

type Entries = Vec<(String, Record)>;

pub(crate) enum VaultSyncEdit {
    Remove(String),
    Save(Option<String>, Box<Record>),
}

impl Store {
    pub(crate) fn sync_records(&self, kind: RecordKind) -> Result<Entries, String> {
        if !matches!(kind, RecordKind::Login | RecordKind::Address) || !self.path().exists() {
            return Ok(Vec::new());
        }
        let conn = self.connect()?;
        read_kind(self, &conn, kind)
    }

    pub(crate) fn apply_sync(
        &self,
        kind: RecordKind,
        edit: impl FnOnce(Entries) -> Vec<VaultSyncEdit>,
    ) -> Result<(), String> {
        if !matches!(kind, RecordKind::Login | RecordKind::Address) {
            return Ok(());
        }
        let mut conn = self.connect()?;
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(storage)?;
        let existing = read_kind(self, &tx, kind)?;
        let ids: BTreeSet<_> = existing.iter().map(|(id, _)| id.clone()).collect();
        let changes = edit(existing);
        if changes.is_empty() {
            return Ok(());
        }
        let mut count: usize = tx
            .query_row("SELECT count(*) FROM records", [], |row| row.get(0))
            .map_err(storage)?;
        let key = self.key(count == 0)?;
        for change in changes {
            match change {
                VaultSyncEdit::Remove(id) if ids.contains(&id) => {
                    count = count.saturating_sub(
                        tx.execute("DELETE FROM records WHERE id = ?1", [id])
                            .map_err(storage)?,
                    );
                }
                VaultSyncEdit::Save(id, record) if record.kind() == kind => {
                    let id = match id {
                        Some(id) if ids.contains(&id) => id,
                        Some(_) => continue,
                        None if count < 500 => {
                            count += 1;
                            random_id()?
                        }
                        None => return Err("Remove an entry before adding another.".into()),
                    };
                    let encrypted = encrypt(&key, &id, &record)?;
                    tx.execute(
                        "INSERT INTO records(id, data) VALUES (?1, ?2) ON CONFLICT(id) DO UPDATE SET data = excluded.data",
                        params![id, encrypted],
                    ).map_err(storage)?;
                }
                _ => {}
            }
        }
        tx.commit().map_err(storage)
    }
}

fn read_kind(store: &Store, conn: &Connection, kind: RecordKind) -> Result<Entries, String> {
    let mut statement = conn
        .prepare("SELECT id, data FROM records ORDER BY rowid DESC")
        .map_err(storage)?;
    let mut rows = statement.query([]).map_err(storage)?;
    let Some(first) = rows.next().map_err(storage)? else {
        return Ok(Vec::new());
    };
    let key = store.key(false)?;
    let decode = |row: &rusqlite::Row<'_>| -> Result<Option<(String, Record)>, String> {
        let id: String = row.get(0).map_err(storage)?;
        let encrypted: Vec<u8> = row.get(1).map_err(storage)?;
        let record = decrypt(&key, &id, &Zeroizing::new(encrypted))?;
        Ok((record.kind() == kind).then_some((id, record)))
    };
    let mut result = Vec::new();
    if let Some(entry) = decode(first)? {
        result.push(entry);
    }
    while let Some(row) = rows.next().map_err(storage)? {
        if let Some(entry) = decode(row)? {
            result.push(entry);
        }
    }
    Ok(result)
}
