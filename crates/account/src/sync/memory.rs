//! An in-memory [`SyncStore`]: the reference for what a real store must do, and what the tests use.
//!
//! A real store (the profile's bookmark and history files, the password vault) keeps the same four things for each
//! collection: the records, a change number for each local edit, the cursor, and whether a record was ever synced.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::{Cursor, LocalChanges, LocalVersion, SyncStore};
use crate::{error::Result, protocol::Collection, record::PlainRecord};

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Entry {
    record: PlainRecord,
    /// The local change number of the last local edit; 0 for a record that came from the server and was not edited.
    change: u64,
    /// Whether the server holds (or held) this record, as far as this store knows.
    synced: bool,
}

/// The serializable contents include decrypted records. Encrypt any persisted checkpoint.
#[derive(Default, Deserialize, Serialize)]
pub struct MemoryStore {
    device: String,
    counter: u64,
    data: HashMap<Collection, BTreeMap<String, Entry>>,
    cursors: HashMap<Collection, Cursor>,
}

impl MemoryStore {
    /// A store for the device `device_id` (its edits are written under that id).
    pub fn new(device_id: impl Into<String>) -> Self {
        Self {
            device: device_id.into(),
            ..Self::default()
        }
    }

    fn entries(&mut self, collection: Collection) -> &mut BTreeMap<String, Entry> {
        self.data.entry(collection).or_default()
    }

    /// A local edit: inserts or replaces a record, as the person making a change would.
    pub fn put(&mut self, collection: Collection, mut record: PlainRecord) {
        self.counter += 1;
        record.device = self.device.clone();
        let synced = self
            .data
            .get(&collection)
            .and_then(|map| map.get(&record.id))
            .is_some_and(|old| old.synced);
        let change = self.counter;
        self.entries(collection).insert(
            record.id.clone(),
            Entry {
                record,
                change,
                synced,
            },
        );
    }

    /// A local deletion: the record becomes a tombstone that is synced like any edit.
    pub fn delete(&mut self, collection: Collection, id: &str, updated_at: u64) {
        let schema = self
            .data
            .get(&collection)
            .and_then(|map| map.get(id))
            .map_or(1, |entry| entry.record.schema);
        self.put(collection, PlainRecord::tombstone(id, updated_at, schema));
    }

    /// The record with this id, tombstones included.
    pub fn get(&self, collection: Collection, id: &str) -> Option<&PlainRecord> {
        self.data
            .get(&collection)?
            .get(id)
            .map(|entry| &entry.record)
    }

    /// Forgets a record locally, including a pending edit, without publishing a deletion.
    /// Used when a local privacy choice makes a record ineligible for sync.
    pub fn forget(&mut self, collection: Collection, id: &str) {
        if let Some(records) = self.data.get_mut(&collection) {
            records.remove(id);
        }
    }

    /// The live records.
    pub fn live(&self, collection: Collection) -> Vec<&PlainRecord> {
        self.data
            .get(&collection)
            .map(|map| {
                map.values()
                    .map(|entry| &entry.record)
                    .filter(|record| !record.deleted)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// How many records (tombstones too) the store holds.
    pub fn len(&self, collection: Collection) -> usize {
        self.data.get(&collection).map_or(0, BTreeMap::len)
    }

    pub fn is_empty(&self, collection: Collection) -> bool {
        self.len(collection) == 0
    }
}

impl SyncStore for MemoryStore {
    fn cursor(&self, collection: Collection) -> Result<Cursor> {
        Ok(self.cursors.get(&collection).copied().unwrap_or_default())
    }

    fn set_cursor(&mut self, collection: Collection, cursor: Cursor) -> Result<()> {
        // Everything edited up to the pushed position is now on the server.
        for entry in self.entries(collection).values_mut() {
            if entry.change <= cursor.local {
                entry.synced = true;
            }
        }
        self.cursors.insert(collection, cursor);
        Ok(())
    }

    fn changes_since(
        &self,
        collection: Collection,
        after: u64,
        limit: usize,
    ) -> Result<LocalChanges> {
        let mut changed: Vec<&Entry> = self
            .data
            .get(&collection)
            .map(|map| map.values().filter(|entry| entry.change > after).collect())
            .unwrap_or_default();
        changed.sort_by_key(|entry| entry.change);
        changed.truncate(limit);
        let up_to = changed.last().map_or(after, |entry| entry.change);
        Ok(LocalChanges {
            records: changed
                .into_iter()
                .map(|entry| entry.record.clone())
                .collect(),
            up_to,
        })
    }

    fn local_versions(
        &self,
        collection: Collection,
        ids: &[String],
    ) -> Result<HashMap<String, LocalVersion>> {
        let Some(map) = self.data.get(&collection) else {
            return Ok(HashMap::new());
        };
        Ok(ids
            .iter()
            .filter_map(|id| {
                let record = &map.get(id)?.record;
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
        let map = self.entries(collection);
        for record in records {
            map.insert(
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
        let mut counter = self.counter;
        let map = self.entries(collection);
        for entry in map.values_mut() {
            counter += 1;
            entry.change = counter;
            entry.synced = false;
        }
        self.counter = counter;
        Ok(())
    }

    fn synced_ids(&self, collection: Collection) -> Result<Vec<String>> {
        Ok(self
            .data
            .get(&collection)
            .map(|map| {
                map.values()
                    .filter(|entry| entry.synced && !entry.record.deleted)
                    .map(|entry| entry.record.id.clone())
                    .collect::<HashSet<_>>()
                    .into_iter()
                    .collect()
            })
            .unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::record::random_id;

    fn page(title: &str, at: u64) -> (String, PlainRecord) {
        let id = random_id();
        (
            id.clone(),
            PlainRecord::new(id, at, 1, json!({ "title": title })),
        )
    }

    #[test]
    fn local_edits_are_changes_and_pulled_records_are_not() {
        let mut store = MemoryStore::new("dev-a");
        let (a, record) = page("a", 10);
        store.put(Collection::Bookmarks, record);
        let (_, remote) = page("remote", 11);
        store.apply(Collection::Bookmarks, vec![remote]).unwrap();
        let changes = store.changes_since(Collection::Bookmarks, 0, 500).unwrap();
        assert_eq!(changes.records.len(), 1);
        assert_eq!(changes.records[0].id, a);
        assert_eq!(changes.records[0].device, "dev-a");
        assert_eq!(changes.up_to, 1);
        // Nothing is left once the cursor has passed it.
        assert!(
            store
                .changes_since(Collection::Bookmarks, 1, 500)
                .unwrap()
                .records
                .is_empty()
        );
        assert_eq!(
            store
                .changes_since(Collection::Bookmarks, 1, 500)
                .unwrap()
                .up_to,
            1
        );
        assert_eq!(store.len(Collection::Bookmarks), 2);
    }

    #[test]
    fn changes_come_in_order_and_in_pages() {
        let mut store = MemoryStore::new("dev-a");
        for index in 0..5 {
            store.put(Collection::History, page(&index.to_string(), index).1);
        }
        let first = store.changes_since(Collection::History, 0, 2).unwrap();
        assert_eq!(first.records.len(), 2);
        assert_eq!(first.up_to, 2);
        let rest = store
            .changes_since(Collection::History, first.up_to, 10)
            .unwrap();
        assert_eq!(rest.records.len(), 3);
        assert_eq!(rest.up_to, 5);
    }

    #[test]
    fn a_deletion_is_a_change_that_keeps_the_record_as_a_tombstone() {
        let mut store = MemoryStore::new("dev-a");
        let (id, record) = page("x", 1);
        store.put(Collection::Bookmarks, record);
        store.delete(Collection::Bookmarks, &id, 2);
        assert!(store.get(Collection::Bookmarks, &id).unwrap().deleted);
        assert!(store.live(Collection::Bookmarks).is_empty());
        let changes = store.changes_since(Collection::Bookmarks, 0, 10).unwrap();
        assert_eq!(changes.records.len(), 1);
        assert!(changes.records[0].deleted);
    }

    #[test]
    fn what_was_pushed_or_pulled_counts_as_synced_and_a_wipe_changes_everything_again() {
        let mut store = MemoryStore::new("dev-a");
        let (a, record) = page("a", 1);
        store.put(Collection::Bookmarks, record);
        let (_, remote) = page("remote", 1);
        store.apply(Collection::Bookmarks, vec![remote]).unwrap();
        assert_eq!(store.synced_ids(Collection::Bookmarks).unwrap().len(), 1); // only the pulled one
        store
            .set_cursor(
                Collection::Bookmarks,
                Cursor {
                    seq: 5,
                    epoch: 0,
                    local: 1,
                },
            )
            .unwrap();
        let synced = store.synced_ids(Collection::Bookmarks).unwrap();
        assert_eq!(synced.len(), 2);
        assert!(synced.contains(&a));
        // After the server wiped the collection every record is a pending change again.
        store.mark_all_changed(Collection::Bookmarks).unwrap();
        let cursor = store.cursor(Collection::Bookmarks).unwrap();
        assert_eq!(
            store
                .changes_since(Collection::Bookmarks, cursor.local, 500)
                .unwrap()
                .records
                .len(),
            2
        );
        assert!(store.synced_ids(Collection::Bookmarks).unwrap().is_empty());
    }

    #[test]
    fn versions_report_the_time_and_the_writer() {
        let mut store = MemoryStore::new("dev-a");
        let (id, record) = page("a", 42);
        store.put(Collection::Settings, record);
        let versions = store
            .local_versions(Collection::Settings, &[id.clone(), "other".into()])
            .unwrap();
        assert_eq!(versions.len(), 1);
        assert_eq!(
            versions[&id],
            LocalVersion {
                updated_at: 42,
                device: "dev-a".into()
            }
        );
    }
}
