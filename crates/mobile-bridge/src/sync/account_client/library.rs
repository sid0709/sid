//! This device's opt-in library sync. Network calls run without the library lock. A collection
//! with newer local edits is picked up on the next pass, before its remote projection is saved.

#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs::File,
    io::{ErrorKind, Read as _},
    mem,
    path::PathBuf,
    sync::Arc,
};

use account::{
    Account, AccountKey, Collection, Error, PlainRecord, SessionState, SyncEngine, SyncStore as _,
    crypto::{NONCE_LEN, TAG_LEN, b64_decode_fixed},
    schema::{HistoryRecord, ReadingListRecord, RecordIds, Schema},
    sync::MemoryStore,
};
use browser_core::{HISTORY_LIMIT, Link, Profile};
use profile_sync::{bookmarks, title, web_url};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::{files, library::MobileLibrary};

use super::{MobileAccount, SyncError, now_ms};

const CHECKPOINT_LIMIT: usize = 64 * 1024 * 1024;

/// Which locally stored collections this device may send or receive. Each starts off.
#[derive(Clone, Copy, Debug, Default, uniffi::Record)]
pub struct MobileLibrarySyncChoices {
    pub bookmarks: bool,
    pub history: bool,
    pub reading_list: bool,
}

impl MobileLibrarySyncChoices {
    fn collections(self) -> Vec<Collection> {
        [
            (self.bookmarks, Collection::Bookmarks),
            (self.history, Collection::History),
            (self.reading_list, Collection::ReadingList),
        ]
        .into_iter()
        .filter_map(|(enabled, collection)| enabled.then_some(collection))
        .collect()
    }
}

#[uniffi::export]
impl MobileAccount {
    /// Sync regular-profile data for the explicitly enabled collections. Returns whether the
    /// local library changed. Call off the UI thread, with the app's regular library only.
    pub fn refresh_library(
        &self,
        library: Arc<MobileLibrary>,
        choices: MobileLibrarySyncChoices,
    ) -> Result<bool, SyncError> {
        self.ensure_enabled()?;
        let collections = choices.collections();
        if collections.is_empty() {
            return Ok(false);
        }
        self.operate(|device| refresh(device.sync.account(), &library, &collections))
    }
}

#[derive(Deserialize, Serialize)]
struct State {
    records: MemoryStore,
    /// Fingerprints of the last local view, including everything applied from the server.
    observed: BTreeMap<Collection, BTreeMap<String, String>>,
}

impl State {
    fn new(device: &str) -> Self {
        Self {
            records: MemoryStore::new(device),
            observed: BTreeMap::new(),
        }
    }

    fn observe(
        &mut self,
        collection: Collection,
        profile: &Profile,
        ids: &RecordIds,
        now: u64,
    ) -> bool {
        let mut changed = self.forget_excluded(collection, profile);
        let records = capture(collection, profile, ids, &self.records);
        let next = fingerprints(ids, collection, &records);
        let previous = self.observed.entry(collection).or_default();
        let initial = previous.is_empty() && self.records.is_empty(collection);
        for mut record in records {
            let kept = self.records.get(collection, &record.id);
            if kept.is_some_and(|old| !old.deleted && old.data == record.data)
                || next.get(&record.id) == previous.get(&record.id)
            {
                continue;
            }
            if !initial {
                record.updated_at = record.updated_at.max(now).max(next_time(kept));
            }
            self.records.put(collection, record);
            changed = true;
        }
        for id in previous.keys().filter(|id| !next.contains_key(*id)) {
            if let Some(kept) = self.records.get(collection, id)
                && !kept.deleted
                && !protect_missing_history(collection, profile, kept)
            {
                self.records
                    .delete(collection, id, now.max(next_time(Some(kept))));
                changed = true;
            }
        }
        if *previous != next {
            *previous = next;
            changed = true;
        }
        changed
    }

    fn forget_excluded(&mut self, collection: Collection, profile: &Profile) -> bool {
        if collection != Collection::History
            || profile.preferences.history_text.excluded_hosts.is_empty()
        {
            return false;
        }
        let ids: Vec<_> = self
            .records
            .live(collection)
            .into_iter()
            .filter_map(|record| {
                let history = HistoryRecord::from_record(record).ok()?;
                excluded(profile, &history.url).then(|| record.id.clone())
            })
            .collect();
        for id in &ids {
            self.records.forget(collection, id);
        }
        !ids.is_empty()
    }

    fn remember(&mut self, collection: Collection, profile: &Profile, ids: &RecordIds) -> bool {
        let projected = capture(collection, profile, ids, &self.records);
        let next = fingerprints(ids, collection, &projected);
        let previous = self.observed.entry(collection).or_default();
        if *previous == next {
            return false;
        }
        *previous = next;
        true
    }
}

struct Checkpoint {
    path: PathBuf,
    scope: String,
    key: AccountKey,
}

impl Checkpoint {
    fn new(
        library: &MobileLibrary,
        session: &SessionState,
        ids: &RecordIds,
    ) -> account::Result<Self> {
        let scope = format!(
            "mobile-library-v1\0{}\0{}\0{}\0{}",
            session.server,
            session.account_id,
            session.device_id,
            library
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy(),
        );
        let name = ids.keyed(Collection::Settings, &scope);
        let key = Zeroizing::new(b64_decode_fixed::<32>(&session.account_key)?);
        Ok(Self {
            path: files::sibling(&library.path, &format!("mobile-sync-{name}.bin")),
            scope,
            key: AccountKey::from_bytes(*key),
        })
    }

    fn load(&self, device: &str) -> account::Result<State> {
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(State::new(device)),
            Err(error) => return Err(storage(error)),
        };
        let mut bytes = Vec::new();
        file.take((CHECKPOINT_LIMIT + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(storage)?;
        if bytes.len() > CHECKPOINT_LIMIT {
            return Err(Error::Store(
                "mobile library sync checkpoint is too large".into(),
            ));
        }
        let bytes = self.key.open_sync_checkpoint(&self.scope, &bytes)?;
        serde_json::from_slice(&bytes).map_err(storage)
    }

    fn save(&self, state: &State) -> account::Result<()> {
        let bytes = Zeroizing::new(serde_json::to_vec(state).map_err(storage)?);
        if bytes.len() > CHECKPOINT_LIMIT - 1 - NONCE_LEN - TAG_LEN {
            return Err(Error::Store(
                "mobile library sync checkpoint is too large".into(),
            ));
        }
        let sealed = self.key.seal_sync_checkpoint(&self.scope, &bytes)?;
        files::write_atomic(&self.path, &sealed).map_err(storage)
    }
}

fn storage(_: impl std::fmt::Display) -> Error {
    Error::Store("could not read or write mobile library sync data".into())
}

fn refresh(
    account: &Account,
    library: &MobileLibrary,
    collections: &[Collection],
) -> account::Result<bool> {
    let session = account.session_state().ok_or(Error::SignedOut)?;
    let ids = account.record_ids();
    let file = Checkpoint::new(library, &session, &ids)?;
    let mut state = file.load(&session.device_id)?;
    let base = library.state().profile.clone();
    let now = now_ms();
    let mut dirty = false;
    for &collection in collections {
        dirty |= state.observe(collection, &base, &ids, now);
    }
    if dirty {
        // Keep edits and their original versions if the process is interrupted during a push.
        file.save(&state)?;
    }
    let mut sync = SyncEngine::new(account.clone(), mem::take(&mut state.records));
    let mut synced = false;
    let outcome = collections.iter().try_for_each(|&collection| {
        let cursor = sync.store().cursor(collection)?;
        let result = sync.sync_collection(collection);
        synced |= cursor != sync.store().cursor(collection)?
            || result.as_ref().is_ok_and(|report| !report.is_quiet());
        result.map(|_| ())
    });
    state.records = sync.into_store();
    for &collection in collections {
        synced |= state.forget_excluded(collection, &base);
    }
    if synced || outcome.is_err() {
        // The checkpoint must keep remote versions before those records are written locally.
        // A failed pass can also have partial pulls or successful pushes to retain.
        file.save(&state)?;
    }
    outcome?;
    let (changed, observed) = apply(library, &base, &mut state, collections, &ids)?;
    if observed {
        file.save(&state)?;
    }
    Ok(changed)
}

fn apply(
    library: &MobileLibrary,
    base: &Profile,
    state: &mut State,
    collections: &[Collection],
    ids: &RecordIds,
) -> account::Result<(bool, bool)> {
    let mut library_state = library.state();
    let mut next = library_state.profile.clone();
    let mut observed = false;
    for &collection in collections {
        let remote = state.records.live(collection);
        match collection {
            Collection::Bookmarks if next.bookmarks == base.bookmarks => {
                next.bookmarks = bookmarks::materialize(remote, &next.bookmarks);
            }
            Collection::History
                if next.history == base.history
                    && next.preferences.history_text == base.preferences.history_text =>
            {
                next.history = links(remote, &next.history, |record| {
                    let visit = HistoryRecord::from_record(record).ok()?;
                    (!excluded(&next, &visit.url)).then_some((
                        visit.url,
                        visit.title,
                        visit.last_visit,
                    ))
                });
                next.history.extend(
                    base.history
                        .iter()
                        .filter(|link| !web_url(&link.url) || excluded(base, &link.url))
                        .cloned(),
                );
                next.history
                    .sort_by_key(|link| std::cmp::Reverse(link.visited_at));
                next.history.truncate(HISTORY_LIMIT);
            }
            Collection::ReadingList if next.reading_list == base.reading_list => {
                next.reading_list = links(remote, &next.reading_list, |record| {
                    let page = ReadingListRecord::from_record(record).ok()?;
                    Some((page.url, page.title, page.added_at))
                });
                next.reading_list.extend(
                    base.reading_list
                        .iter()
                        .filter(|link| !web_url(&link.url))
                        .cloned(),
                );
            }
            _ => continue,
        }
        observed |= state.remember(collection, &next, ids);
    }
    if next == library_state.profile {
        return Ok((false, observed));
    }
    next.save_to(&library.path, &mut library_state.files)
        .map_err(storage)?;
    library_state.profile = next;
    Ok((true, observed))
}

fn capture(
    collection: Collection,
    profile: &Profile,
    ids: &RecordIds,
    store: &MemoryStore,
) -> Vec<PlainRecord> {
    match collection {
        Collection::Bookmarks => {
            bookmarks::capture(&profile.bookmarks, ids, store.live(collection).into_iter())
        }
        Collection::History => capture_links(&profile.history, |link| {
            if excluded(profile, &link.url) {
                return None;
            }
            let time = epoch_ms(link);
            HistoryRecord {
                url: link.url.clone(),
                title: title(&link.title),
                last_visit: time,
                visits: 1,
            }
            .to_record(ids.keyed(collection, &link.url), time.max(1))
            .ok()
        }),
        Collection::ReadingList => capture_links(&profile.reading_list, |link| {
            let time = epoch_ms(link);
            let id = ids.keyed(collection, &link.url);
            let read = store
                .get(collection, &id)
                .and_then(|record| ReadingListRecord::from_record(record).ok())
                .is_some_and(|record| record.read);
            ReadingListRecord {
                url: link.url.clone(),
                title: title(&link.title),
                added_at: time,
                read,
            }
            .to_record(id, time.max(1))
            .ok()
        }),
        _ => Vec::new(),
    }
}

fn capture_links(
    links: &[Link],
    record: impl Fn(&Link) -> Option<PlainRecord>,
) -> Vec<PlainRecord> {
    let mut seen = HashSet::new();
    links
        .iter()
        .filter(|link| web_url(&link.url) && seen.insert(&link.url))
        .filter_map(record)
        .collect()
}

fn links(
    mut records: Vec<&PlainRecord>,
    previous: &[Link],
    fields: impl Fn(&PlainRecord) -> Option<(String, String, u64)>,
) -> Vec<Link> {
    records.sort_by(|left, right| {
        right
            .updated_at
            .cmp(&left.updated_at)
            .then_with(|| left.id.cmp(&right.id))
    });
    let previous: HashMap<_, _> = previous
        .iter()
        .map(|link| (link.url.as_str(), link))
        .collect();
    let mut seen = HashSet::new();
    records
        .into_iter()
        .filter_map(|record| {
            let (url, label, time) = fields(record)?;
            if !web_url(&url) || !seen.insert(url.clone()) {
                return None;
            }
            let mut link = previous
                .get(url.as_str())
                .map_or_else(|| Link::new("", &url), |link| (*link).clone());
            link.title = title(&label);
            link.visited_at = (time > 0).then_some(time / 1000);
            Some(link)
        })
        .collect()
}

fn protect_missing_history(
    collection: Collection,
    profile: &Profile,
    record: &PlainRecord,
) -> bool {
    collection == Collection::History
        && HistoryRecord::from_record(record).is_ok_and(|visit| {
            excluded(profile, &visit.url)
                || (profile.history.len() >= HISTORY_LIMIT
                    && profile
                        .history
                        .last()
                        .is_some_and(|last| visit.last_visit <= epoch_ms(last)))
        })
}

pub(super) fn fingerprints(
    ids: &RecordIds,
    collection: Collection,
    records: &[PlainRecord],
) -> BTreeMap<String, String> {
    records
        .iter()
        .map(|record| {
            let fingerprint = ids.keyed(collection, &format!("mobile-observed\0{}", record.data));
            (record.id.clone(), fingerprint)
        })
        .collect()
}

pub(super) fn next_time(record: Option<&PlainRecord>) -> u64 {
    record.map_or(0, |record| record.updated_at.saturating_add(1))
}

fn excluded(profile: &Profile, address: &str) -> bool {
    browser_core::shield_host(address)
        .is_some_and(|host| profile.preferences.history_text.excludes(&host))
}

fn epoch_ms(link: &Link) -> u64 {
    link.visited_at.unwrap_or_default().saturating_mul(1000)
}
