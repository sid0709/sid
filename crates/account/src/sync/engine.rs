//! The engine: pull, resolve and push, collection by collection.

use super::*;

/// The collections synced by default (the two reserved for later features are left out).
pub const DEFAULT_COLLECTIONS: [Collection; 8] = [
    Collection::Settings,
    Collection::Bookmarks,
    Collection::ReadingList,
    Collection::Passwords,
    Collection::Autofill,
    Collection::Extensions,
    Collection::Tabs,
    Collection::History,
];

pub struct SyncEngine<S: SyncStore> {
    account: Account,
    store: S,
    collections: Vec<Collection>,
}

impl<S: SyncStore> SyncEngine<S> {
    pub fn new(account: Account, store: S) -> Self {
        Self {
            account,
            store,
            collections: DEFAULT_COLLECTIONS.to_vec(),
        }
    }

    /// Syncs only these collections.
    pub fn with_collections(mut self, collections: &[Collection]) -> Self {
        self.collections = collections.to_vec();
        self
    }

    pub fn account(&self) -> &Account {
        &self.account
    }

    pub fn store(&self) -> &S {
        &self.store
    }

    pub fn store_mut(&mut self) -> &mut S {
        &mut self.store
    }

    pub fn into_store(self) -> S {
        self.store
    }

    /// Syncs every collection once. A failure of one does not stop the others, except that no answer from the
    /// network (or a signed-out device) ends the pass.
    pub fn sync_all(&mut self) -> SyncReport {
        let mut report = SyncReport::default();
        for collection in self.collections.clone() {
            match self.sync_collection(collection) {
                Ok(done) => report.collections.push((collection, done)),
                Err(error) => {
                    let stop = error.is_transient() || matches!(error, Error::SignedOut);
                    report.errors.push((collection, error));
                    if stop {
                        break;
                    }
                }
            }
        }
        report
    }

    /// One collection: pull, push, and pull again when the push met another device's writes.
    pub fn sync_collection(&mut self, collection: Collection) -> Result<CollectionReport> {
        let mut report = CollectionReport::default();
        for _ in 0..ROUNDS {
            self.pull(collection, &mut report)?;
            if !self.push(collection, &mut report)? {
                break;
            }
        }
        if collection == Collection::Tabs {
            // The tabs were synced; a failure of this tidying is tried again at the next pass.
            if let Err(Error::SignedOut) = self.forget_removed_devices(&mut report) {
                return Err(Error::SignedOut);
            }
        }
        Ok(report)
    }

    /// The server cannot delete a record on its own (deletions are sealed with the account key), so when it drops a
    /// removed device's open tabs, the devices that still hold them notice here: a tabs record whose id is no longer
    /// in the device list belongs to a device that is gone.
    fn forget_removed_devices(&mut self, report: &mut CollectionReport) -> Result<()> {
        let alive: HashSet<String> = self
            .account
            .devices()?
            .into_iter()
            .map(|device| device.id)
            .collect();
        let now = self.account.now() * 1000;
        let version = schema::current_version(Collection::Tabs);
        let gone: Vec<PlainRecord> = self
            .store
            .synced_ids(Collection::Tabs)?
            .into_iter()
            .filter(|id| !alive.contains(id))
            .map(|id| PlainRecord::tombstone(id, now, version))
            .collect();
        if !gone.is_empty() {
            report.deleted_elsewhere += gone.len();
            self.store.apply(Collection::Tabs, gone)?;
        }
        Ok(())
    }

    /// Forgets how far a collection was pulled, so that the next sync reads it all again (after an update that
    /// understands a newer schema, which earlier passes skipped).
    pub fn reset_cursor(&mut self, collection: Collection) -> Result<()> {
        let mut cursor = self.store.cursor(collection)?;
        cursor.seq = 0;
        self.store.set_cursor(collection, cursor)
    }

    fn pull(&mut self, collection: Collection, report: &mut CollectionReport) -> Result<()> {
        let account_id = self.account.account_id()?;
        let own_device = self.account.device_id()?;
        let mut cursor = self.store.cursor(collection)?;
        // While a `horizon` reset is read, the ids the server lists (to find what it no longer knows).
        let mut listed: Option<HashSet<String>> = None;
        loop {
            let mut path = format!(
                "/v1/sync/{}?after={}&limit={BATCH}",
                collection.name(),
                cursor.seq
            );
            if cursor.seq > 0 {
                path.push_str(&format!("&epoch={}", cursor.epoch));
            }
            let page: PullResponse = self.account.authed(Method::Get, &path, None::<&()>)?;
            if page.reset.is_none() && page.epoch == cursor.epoch && page.head < cursor.seq {
                // Sequence numbers never go back. A server whose head is behind what this device already read has
                // been restored from an older copy, or is showing an older state on purpose.
                return Err(Error::Protocol(
                    "the server's copy is older than what this device has already read".into(),
                ));
            }
            match page.reset {
                Some(ResetReason::Wipe) => {
                    report.wiped = true;
                    self.store.mark_all_changed(collection)?;
                }
                Some(ResetReason::Horizon) => listed = Some(HashSet::new()),
                None => {}
            }

            let mut incoming = Vec::with_capacity(page.records.len());
            for wire in &page.records {
                if let Some(listed) = &mut listed {
                    listed.insert(wire.id.clone());
                }
                if wire.schema > schema::current_version(collection) {
                    report.unsupported += 1;
                    continue;
                }
                match open_record(self.account.key(), &account_id, collection, wire) {
                    Ok(record) => incoming.push(record),
                    Err(_) => report.undecryptable += 1,
                }
            }
            report.pulled += incoming.len();
            let ids: Vec<String> = incoming.iter().map(|record| record.id.clone()).collect();
            let locals = self.store.local_versions(collection, &ids)?;
            let mut winners = Vec::new();
            for record in incoming {
                let wins = locals.get(&record.id).is_none_or(|local| {
                    let writer = if local.device.is_empty() {
                        own_device.as_str()
                    } else {
                        local.device.as_str()
                    };
                    is_newer(
                        (record.updated_at, &record.device),
                        (local.updated_at, writer),
                    )
                });
                if wins {
                    winners.push(record);
                } else {
                    report.kept_local += 1;
                }
            }
            if !winners.is_empty() {
                report.applied += winners.len();
                self.store.apply(collection, winners)?;
            }
            cursor.seq = page.next;
            cursor.epoch = page.epoch;
            self.store.set_cursor(collection, cursor)?;
            if !page.more {
                break;
            }
        }
        if let Some(listed) = listed {
            self.reconcile_deletions(collection, &listed, report)?;
        }
        Ok(())
    }

    /// After a `horizon` reset: what this store synced before and the server no longer lists was deleted elsewhere,
    /// unless it has an edit of its own waiting to be pushed (that one stays and is pushed again).
    fn reconcile_deletions(
        &mut self,
        collection: Collection,
        listed: &HashSet<String>,
        report: &mut CollectionReport,
    ) -> Result<()> {
        let mut pending = HashSet::new();
        let mut after = self.store.cursor(collection)?.local;
        loop {
            let changes = self.store.changes_since(collection, after, BATCH)?;
            pending.extend(changes.records.iter().map(|record| record.id.clone()));
            if changes.records.len() < BATCH {
                break;
            }
            after = changes.up_to;
        }
        let now = self.account.now() * 1000;
        let version = schema::current_version(collection);
        let gone: Vec<PlainRecord> = self
            .store
            .synced_ids(collection)?
            .into_iter()
            .filter(|id| !listed.contains(id) && !pending.contains(id))
            .map(|id| PlainRecord::tombstone(id, now, version))
            .collect();
        if !gone.is_empty() {
            report.deleted_elsewhere += gone.len();
            self.store.apply(collection, gone)?;
        }
        Ok(())
    }

    /// Pushes the local edits. True when another device wrote in the meantime (or a push was stale), so that the
    /// caller pulls again.
    fn push(&mut self, collection: Collection, report: &mut CollectionReport) -> Result<bool> {
        let account_id = self.account.account_id()?;
        let mut needs_pull = false;
        loop {
            let mut cursor = self.store.cursor(collection)?;
            let changes = self.store.changes_since(collection, cursor.local, BATCH)?;
            if changes.records.is_empty() {
                if changes.up_to > cursor.local {
                    cursor.local = changes.up_to;
                    self.store.set_cursor(collection, cursor)?;
                }
                return Ok(needs_pull);
            }
            let mut wires = Vec::with_capacity(changes.records.len());
            for record in &changes.records {
                match seal_record(self.account.key(), &account_id, collection, record) {
                    Ok(wire) => wires.push(wire),
                    Err(_) => report.rejected.push((record.id.clone(), "invalid".into())),
                }
            }
            let mut applied_here = 0u64;
            let (mut head, mut epoch) = (cursor.seq, cursor.epoch);
            for chunk in chunks(&wires) {
                let answer: PushResponse = self.account.authed(
                    Method::Post,
                    &format!("/v1/sync/{}", collection.name()),
                    Some(&PushRequest { records: chunk }),
                )?;
                for result in &answer.results {
                    match result.status {
                        PushStatus::Applied => {
                            report.pushed += 1;
                            applied_here += 1;
                        }
                        PushStatus::Stale => {
                            report.stale += 1;
                            needs_pull = true;
                        }
                        PushStatus::Rejected => report.rejected.push((
                            result.id.clone(),
                            result.error.clone().unwrap_or_else(|| "rejected".into()),
                        )),
                    }
                }
                head = answer.head;
                epoch = answer.epoch;
            }
            if epoch == cursor.epoch && head == cursor.seq + applied_here {
                // Nobody else wrote: what this device pushed need not be pulled back.
                cursor.seq = head;
            } else {
                needs_pull = true;
            }
            cursor.local = changes.up_to;
            self.store.set_cursor(collection, cursor)?;
            if changes.records.len() < BATCH {
                return Ok(needs_pull);
            }
        }
    }
}

/// Splits records into requests that stay under the server's body limit.
pub(super) fn chunks(wires: &[WireRecord]) -> Vec<&[WireRecord]> {
    let mut out = Vec::new();
    let (mut start, mut size) = (0, 0);
    for (index, wire) in wires.iter().enumerate() {
        let weight = wire.payload.len() + 160;
        if index > start && size + weight > PUSH_BUDGET {
            out.push(&wires[start..index]);
            start = index;
            size = 0;
        }
        size += weight;
    }
    if start < wires.len() {
        out.push(&wires[start..]);
    }
    out
}

/// Whether a payload is well-formed base64url (a quick check before trusting a record's size).
#[allow(dead_code)]
fn payload_is_encoded(wire: &WireRecord) -> bool {
    wire.deleted || b64_decode(&wire.payload).is_ok()
}
