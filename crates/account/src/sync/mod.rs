//! The sync engine: pull, resolve, push, over a store the host implements (protocol 7.7).
//!
//! [`SyncStore`] is the seam. The host's bookmark, history and password stores implement it; [`MemoryStore`] is a
//! working reference. The engine owns the protocol: cursors, last-writer-wins, resets, batching, quota and clock
//! errors. The store owns persistence and the local change log, which doubles as the offline queue: a change stays
//! in `changes_since` until a push succeeded, however many times the network failed in between.

mod memory;
mod runner;
mod engine;
mod report;

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

pub use memory::MemoryStore;
pub use runner::{RunnerHandle, RunnerOptions, SyncRunner};
pub use engine::{DEFAULT_COLLECTIONS, SyncEngine};
pub use report::{CollectionReport, SyncReport};
#[cfg(test)]
use engine::chunks;

use crate::{
    client::Account,
    crypto::b64_decode,
    error::{Error, Result},
    protocol::{
        Collection, PullResponse, PushRequest, PushResponse, PushStatus, ResetReason, WireRecord,
    },
    record::{PlainRecord, is_newer, open_record, seal_record},
    schema,
    transport::Method,
};

/// Records in one push or pull page.
const BATCH: usize = 500;
/// The most JSON a push request carries, below the server's 1 MiB limit.
const PUSH_BUDGET: usize = 900 * 1024;
/// Rounds of pull and push in one cycle: a push that races another device's needs one more pull.
const ROUNDS: usize = 3;

/// Where a collection stands with the server: the position in the server's numbering, the epoch of the collection
/// (it rises when the collection is erased on the server), and the local change number up to which edits were pushed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct Cursor {
    pub seq: u64,
    pub epoch: u64,
    pub local: u64,
}

/// Local edits not yet pushed.
#[derive(Clone, Debug, Default)]
pub struct LocalChanges {
    /// Oldest edit first; deletions are tombstones.
    pub records: Vec<PlainRecord>,
    /// The change number to store as `Cursor::local` once these are pushed.
    pub up_to: u64,
}

/// What the store holds for a record, to decide a conflict.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LocalVersion {
    pub updated_at: u64,
    /// The device that wrote it; empty for an edit made here (read as this device).
    pub device: String,
}

/// The persistence behind a [`SyncEngine`].
///
/// Contract: every local edit (a new record, a change, a deletion kept as a tombstone) gets a change number above
/// all earlier ones; [`SyncStore::changes_since`] lists the edits with a number above `after`, oldest first.
/// [`SyncStore::apply`] writes what the server sent and is **not** a local edit. Nothing here may call back into
/// the engine.
pub trait SyncStore: Send {
    fn cursor(&self, collection: Collection) -> Result<Cursor>;

    fn set_cursor(&mut self, collection: Collection, cursor: Cursor) -> Result<()>;

    /// Local edits with a change number above `after`: at most `limit`, oldest first, and the highest number among
    /// them (`after` when there are none).
    fn changes_since(
        &self,
        collection: Collection,
        after: u64,
        limit: usize,
    ) -> Result<LocalChanges>;

    /// The version of each of `ids` the store holds (absent ids are not in the answer).
    fn local_versions(
        &self,
        collection: Collection,
        ids: &[String],
    ) -> Result<HashMap<String, LocalVersion>>;

    /// Writes records the server sent, which have already won against the local copy. Tombstones delete.
    fn apply(&mut self, collection: Collection, records: Vec<PlainRecord>) -> Result<()>;

    /// Makes every record of the collection a pending local edit again (the server's copy was erased and this
    /// device's is the one that remains).
    fn mark_all_changed(&mut self, collection: Collection) -> Result<()>;

    /// Ids of the live records the server held as far as this store knows (pulled, or pushed successfully). Used to
    /// find records deleted on another device whose tombstone the server has already pruned; an empty answer means
    /// "do not detect those".
    fn synced_ids(&self, _collection: Collection) -> Result<Vec<String>> {
        Ok(Vec::new())
    }
}

impl<T: SyncStore + ?Sized> SyncStore for Box<T> {
    fn cursor(&self, collection: Collection) -> Result<Cursor> {
        (**self).cursor(collection)
    }

    fn set_cursor(&mut self, collection: Collection, cursor: Cursor) -> Result<()> {
        (**self).set_cursor(collection, cursor)
    }

    fn changes_since(
        &self,
        collection: Collection,
        after: u64,
        limit: usize,
    ) -> Result<LocalChanges> {
        (**self).changes_since(collection, after, limit)
    }

    fn local_versions(
        &self,
        collection: Collection,
        ids: &[String],
    ) -> Result<HashMap<String, LocalVersion>> {
        (**self).local_versions(collection, ids)
    }

    fn apply(&mut self, collection: Collection, records: Vec<PlainRecord>) -> Result<()> {
        (**self).apply(collection, records)
    }

    fn mark_all_changed(&mut self, collection: Collection) -> Result<()> {
        (**self).mark_all_changed(collection)
    }

    fn synced_ids(&self, collection: Collection) -> Result<Vec<String>> {
        (**self).synced_ids(collection)
    }
}

#[cfg(test)]
mod tests;
