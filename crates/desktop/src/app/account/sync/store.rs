use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::{ErrorKind, Read as _, Write as _},
    path::{Path, PathBuf},
};

use account::{
    Account, Collection, Error, PlainRecord, Result, SyncStore,
    crypto::b64_decode_fixed,
    sync::{Cursor, LocalChanges, LocalVersion},
};
use ring::{aead, digest, hkdf};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use zeroize::Zeroizing;

const LIMIT: usize = 64 * 1024 * 1024;
const FORMAT: &[u8] = b"sid-profile-sync-v1";

#[derive(Default, Deserialize, Serialize)]
pub(super) struct Store {
    device: String,
    counter: u64,
    collections: BTreeMap<Collection, Records>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct Records {
    seq: u64,
    epoch: u64,
    local: u64,
    entries: BTreeMap<String, Entry>,
    observed: BTreeMap<String, [u8; 32]>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Entry {
    record: PlainRecord,
    change: u64,
    synced: bool,
}

pub(in crate::app::account) struct File {
    path: PathBuf,
    key: aead::LessSafeKey,
}

impl File {
    pub(super) fn for_account(folder: &Path, account: &Account) -> Result<Self> {
        Self::for_data(folder, account, "sync")
    }

    pub(in crate::app::account) fn for_data(
        folder: &Path,
        account: &Account,
        name: &str,
    ) -> Result<Self> {
        let session = account.session_state().ok_or(Error::SignedOut)?;
        let account_scope = format!("{}\0{}", session.server, session.account_id);
        let key = Zeroizing::new(b64_decode_fixed::<32>(&session.account_key)?);
        let salt = hkdf::Salt::new(hkdf::HKDF_SHA256, FORMAT);
        let root = salt.extract(key.as_slice());
        let labels = if name == "sync" {
            vec![account_scope.as_bytes()]
        } else {
            vec![account_scope.as_bytes(), b"\0", name.as_bytes()]
        };
        let key = root
            .expand(&labels, &aead::AES_256_GCM)
            .map_err(|_| Error::Crypto("local sync key"))?;
        let fingerprint = digest::digest(&digest::SHA256, account_scope.as_bytes());
        let suffix: String = fingerprint
            .as_ref()
            .iter()
            .take(16)
            .map(|byte| format!("{byte:02x}"))
            .collect();
        Ok(Self {
            path: folder.join(format!("account-{name}-{suffix}.bin")),
            key: aead::LessSafeKey::new(key.into()),
        })
    }

    pub(super) fn load(&self, device: &str) -> Result<Store> {
        let saved = self.read::<Store>()?.filter(|store| store.device == device);
        // A new session cannot upload edits or tabs queued under another device.
        Ok(saved.unwrap_or_else(|| Store {
            device: device.into(),
            ..Store::default()
        }))
    }

    pub(in crate::app::account) fn read<T: DeserializeOwned>(&self) -> Result<Option<T>> {
        let file = match fs::File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(storage(error)),
        };
        let mut bytes = Zeroizing::new(Vec::new());
        file.take((LIMIT + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(storage)?;
        // A state that does not open with this key was sealed with another key of the account: it
        // started over, or this profile signed in again and got new keys. What it held belongs to
        // that key, so the sync starts afresh from the server and the next save replaces the file.
        // Failing here instead stopped every sync of the profile for good.
        if bytes.len() < aead::NONCE_LEN + aead::AES_256_GCM.tag_len() || bytes.len() > LIMIT {
            return Ok(None);
        }
        let (nonce, sealed) = bytes.split_at_mut(aead::NONCE_LEN);
        let Ok(nonce) = aead::Nonce::try_assume_unique_for_key(nonce) else {
            return Ok(None);
        };
        let Ok(plain) = self
            .key
            .open_in_place(nonce, aead::Aad::from(FORMAT), sealed)
        else {
            return Ok(None);
        };
        Ok(serde_json::from_slice(plain).ok())
    }

    pub(in crate::app::account) fn save(&self, store: &impl Serialize) -> Result<()> {
        let mut bytes = Zeroizing::new(serde_json::to_vec(store).map_err(storage)?);
        if bytes.len() > LIMIT - aead::NONCE_LEN - aead::AES_256_GCM.tag_len() {
            return Err(Error::Store("local sync state is full".into()));
        }
        let mut nonce = [0; aead::NONCE_LEN];
        getrandom::fill(&mut nonce).map_err(|_| Error::Crypto("local sync nonce"))?;
        let tag = self
            .key
            .seal_in_place_separate_tag(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(FORMAT),
                &mut bytes,
            )
            .map_err(|_| invalid_state())?;
        let folder = self.path.parent().ok_or_else(invalid_state)?;
        let mut file = tempfile::NamedTempFile::new_in(folder).map_err(storage)?;
        file.write_all(&nonce).map_err(storage)?;
        file.write_all(&bytes).map_err(storage)?;
        file.write_all(tag.as_ref()).map_err(storage)?;
        file.as_file().sync_all().map_err(storage)?;
        file.persist(&self.path).map_err(storage)?;
        Ok(())
    }
}

impl Store {
    /// The rows of `collections` in a store of their own, for a thread to sync;
    /// [`Self::merge`] puts them back.
    pub(super) fn part(&self, collections: &[Collection]) -> Self {
        Self {
            device: self.device.clone(),
            counter: self.counter,
            collections: collections
                .iter()
                .filter_map(|it| Some((*it, self.collections.get(it)?.clone())))
                .collect(),
        }
    }

    pub(super) fn merge(&mut self, part: Self) {
        // Changes are numbered within a collection, and each collection had one writer.
        self.counter = self.counter.max(part.counter);
        self.collections.extend(part.collections);
    }

    pub(super) fn live(&self, collection: Collection) -> impl Iterator<Item = &PlainRecord> {
        self.collections
            .get(&collection)
            .into_iter()
            .flat_map(|rows| rows.entries.values())
            .map(|entry| &entry.record)
            .filter(|record| !record.deleted)
    }

    pub(super) fn observe(&mut self, collection: Collection, local: Vec<PlainRecord>, now: u64) {
        let rows = self.collections.entry(collection).or_default();
        let initial = rows.entries.is_empty() && rows.seq == 0;
        let mut observed = BTreeMap::new();
        for mut record in local {
            let mark = fingerprint(&record);
            observed.insert(record.id.clone(), mark);
            let already_applied = rows
                .entries
                .get(&record.id)
                .is_some_and(|entry| !entry.record.deleted && entry.record.data == record.data);
            if !already_applied && rows.observed.get(&record.id) != Some(&mark) {
                // An initial import should not replace another device's version just because a
                // new installation has never seen the record before. Nor should an icon kept
                // here since before this device had its bookmark.
                let yields = match collection {
                    Collection::Tabs => false,
                    Collection::SiteIcons => !rows.entries.contains_key(&record.id),
                    _ => initial,
                };
                if !yields {
                    record.updated_at = now.max(
                        rows.entries
                            .get(&record.id)
                            .map_or(0, |entry| entry.record.updated_at.saturating_add(1)),
                    );
                }
                write_local(rows, &mut self.counter, &self.device, record);
            }
        }
        let removed: Vec<_> = rows
            .observed
            .keys()
            .filter(|id| !observed.contains_key(*id))
            .filter_map(|id| {
                let previous = &rows.entries.get(id)?.record;
                (!previous.deleted).then(|| {
                    PlainRecord::tombstone(
                        id,
                        now.max(previous.updated_at.saturating_add(1)),
                        previous.schema,
                    )
                })
            })
            .collect();
        for tombstone in removed {
            write_local(rows, &mut self.counter, &self.device, tombstone);
        }
        rows.observed = observed;
    }

    /// Whether this device captured the record `id` of `collection` the last time it looked.
    pub(super) fn observed(&self, collection: Collection, id: &str) -> bool {
        self.collections
            .get(&collection)
            .is_some_and(|rows| rows.observed.contains_key(id))
    }

    /// Whether the record `id` of `collection` is a tombstone: removed here or on another device.
    pub(super) fn removed(&self, collection: Collection, id: &str) -> bool {
        self.collections
            .get(&collection)
            .and_then(|rows| rows.entries.get(id))
            .is_some_and(|entry| entry.record.deleted)
    }

    pub(super) fn remember_applied(&mut self, collection: Collection, items: &[PlainRecord]) {
        self.collections.entry(collection).or_default().observed = items
            .iter()
            .map(|record| (record.id.clone(), fingerprint(record)))
            .collect();
    }
}

fn fingerprint(record: &PlainRecord) -> [u8; 32] {
    let bytes = Zeroizing::new(serde_json::to_vec(&record.data).unwrap_or_default());
    digest::digest(&digest::SHA256, &bytes)
        .as_ref()
        .try_into()
        .unwrap()
}

fn write_local(rows: &mut Records, counter: &mut u64, device: &str, mut record: PlainRecord) {
    *counter = counter.saturating_add(1);
    record.device = device.into();
    let synced = rows.entries.get(&record.id).is_some_and(|old| old.synced);
    rows.entries.insert(
        record.id.clone(),
        Entry {
            record,
            change: *counter,
            synced,
        },
    );
}

impl SyncStore for Store {
    fn cursor(&self, collection: Collection) -> Result<Cursor> {
        Ok(self
            .collections
            .get(&collection)
            .map_or_else(Cursor::default, |rows| Cursor {
                seq: rows.seq,
                epoch: rows.epoch,
                local: rows.local,
            }))
    }

    fn set_cursor(&mut self, collection: Collection, cursor: Cursor) -> Result<()> {
        let rows = self.collections.entry(collection).or_default();
        rows.seq = cursor.seq;
        rows.epoch = cursor.epoch;
        rows.local = cursor.local;
        for entry in rows
            .entries
            .values_mut()
            .filter(|entry| entry.change <= cursor.local)
        {
            entry.synced = true;
        }
        Ok(())
    }

    fn changes_since(
        &self,
        collection: Collection,
        after: u64,
        limit: usize,
    ) -> Result<LocalChanges> {
        let mut entries: Vec<_> = self
            .collections
            .get(&collection)
            .into_iter()
            .flat_map(|rows| rows.entries.values())
            .filter(|entry| entry.change > after)
            .collect();
        entries.sort_unstable_by_key(|entry| entry.change);
        entries.truncate(limit);
        Ok(LocalChanges {
            up_to: entries.last().map_or(after, |entry| entry.change),
            records: entries
                .into_iter()
                .map(|entry| entry.record.clone())
                .collect(),
        })
    }

    fn local_versions(
        &self,
        collection: Collection,
        ids: &[String],
    ) -> Result<HashMap<String, LocalVersion>> {
        let Some(rows) = self.collections.get(&collection) else {
            return Ok(HashMap::new());
        };
        Ok(ids
            .iter()
            .filter_map(|id| {
                let record = &rows.entries.get(id)?.record;
                Some((
                    id.clone(),
                    LocalVersion {
                        updated_at: record.updated_at,
                        device: record.device.clone(),
                    },
                ))
            })
            .collect())
    }

    fn apply(&mut self, collection: Collection, records: Vec<PlainRecord>) -> Result<()> {
        let rows = self.collections.entry(collection).or_default();
        for record in records {
            rows.entries.insert(
                record.id.clone(),
                Entry {
                    record,
                    change: 0,
                    synced: true,
                },
            );
        }
        Ok(())
    }

    fn mark_all_changed(&mut self, collection: Collection) -> Result<()> {
        for entry in self
            .collections
            .entry(collection)
            .or_default()
            .entries
            .values_mut()
        {
            self.counter = self.counter.saturating_add(1);
            entry.change = self.counter;
            entry.synced = false;
        }
        Ok(())
    }

    fn synced_ids(&self, collection: Collection) -> Result<Vec<String>> {
        Ok(self
            .collections
            .get(&collection)
            .into_iter()
            .flat_map(|rows| rows.entries.values())
            .filter(|entry| entry.synced && !entry.record.deleted)
            .map(|entry| entry.record.id.clone())
            .collect())
    }
}

fn invalid_state() -> Error {
    Error::Store("could not open local sync state".into())
}

fn storage(error: impl std::fmt::Display) -> Error {
    Error::Store(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::account::tests::sample_account;
    use serde_json::json;

    #[test]
    fn encrypted_checkpoint_retries_local_edits_and_remote_records_do_not_echo() {
        let account = sample_account();
        let folder = tempfile::tempdir().unwrap();
        let file = File::for_account(folder.path(), &account).unwrap();
        let mut store = file.load("device").unwrap();
        let collection = Collection::ReadingList;
        let id = account
            .record_ids()
            .keyed(collection, "https://example.org/private-title");
        let record = PlainRecord::new(&id, 1, 1, json!({"title": "private-title"}));

        store.observe(collection, vec![record.clone()], 100);
        file.save(&store).unwrap();
        let encrypted = fs::read(&file.path).unwrap();
        assert!(
            !encrypted
                .windows("private-title".len())
                .any(|part| part == b"private-title")
        );
        let mut store = file.load("device").unwrap();
        let pending = store.changes_since(collection, 0, 10).unwrap();
        assert_eq!(pending.records.len(), 1);
        assert_eq!(pending.records[0].id, id);

        let remote = PlainRecord::new(&id, 101, 1, json!({"title": "Received"}));
        store.apply(collection, vec![remote.clone()]).unwrap();
        store.remember_applied(collection, std::slice::from_ref(&remote));
        store.observe(collection, vec![remote], 102);
        assert!(
            store
                .changes_since(collection, 0, 10)
                .unwrap()
                .records
                .is_empty()
        );

        store.observe(collection, Vec::new(), 103);
        let changes = store.changes_since(collection, 0, 10).unwrap();
        assert!(changes.records[0].deleted);
        assert_eq!(changes.records[0].id, id);
        assert_eq!(changes.records[0].updated_at, 103);
    }

    #[test]
    fn a_state_sealed_with_another_key_of_the_account_starts_afresh() {
        let account = sample_account();
        let folder = tempfile::tempdir().unwrap();
        let file = File::for_account(folder.path(), &account).unwrap();
        let mut store = file.load("device").unwrap();
        let collection = Collection::ReadingList;
        let id = account.record_ids().keyed(collection, "https://example.org/");
        store.observe(
            collection,
            vec![PlainRecord::new(&id, 1, 1, json!({"title": "old key"}))],
            100,
        );
        file.save(&store).unwrap();

        // The same account and server, a new account key (it started over).
        let other = File {
            path: file.path.clone(),
            key: aead::LessSafeKey::new(
                aead::UnboundKey::new(&aead::AES_256_GCM, &[7; 32]).unwrap(),
            ),
        };
        let fresh = other.load("device").unwrap();
        assert!(fresh.live(collection).next().is_none());
        other.save(&fresh).unwrap();
        assert!(other.load("device").unwrap().live(collection).next().is_none());

        // Neither does a file cut short stop the sync.
        fs::write(&file.path, b"short").unwrap();
        assert!(file.load("device").is_ok());
    }
}
