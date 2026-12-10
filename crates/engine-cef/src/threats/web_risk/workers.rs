//! The worker threads: the list updates and the lookups against the server.

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::Ordering,
        mpsc::Receiver,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use super::protocol::{self, Client, SearchResults};
use super::provider::{Lookup, Shared};
use super::{
    Hash, INITIAL_BACKOFF, MAX_BACKOFF, MAX_CACHE_ENTRIES, MAX_CHECKS, Match, Problem, ThreatType,
};
use crate::ProxyRoute;

pub(super) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

fn route_now(route: &Mutex<ProxyRoute>) -> ProxyRoute {
    *route.lock().unwrap_or_else(|err| err.into_inner())
}

pub(super) fn first_request(time: u64) -> u64 {
    time.saturating_add(u64::from(getrandom::u32().unwrap_or(30) % 61))
}

pub(super) fn list_worker(
    mut client: Client,
    route: &Mutex<ProxyRoute>,
    shared: &Shared,
    folder: PathBuf,
    first_request_at: u64,
) {
    let paths = ThreatType::ALL.map(|kind| folder.join(kind.file()));
    let mut lists = paths
        .each_ref()
        .map(|path| Arc::new(protocol::read(path).unwrap_or_default()));
    let mut scheduled = lists.each_ref().map(|list| list.recommended_next_diff);
    let mut update_after = lists.iter().fold(first_request_at, |earliest, list| {
        earliest.max(list.minimum_next_diff)
    });
    let mut reset = [false; 2];
    let mut retries = [Backoff::default(), Backoff::default()];
    let mut issues = [None; 2];
    let mut last_poll = now();
    while shared.active.load(Ordering::Acquire) {
        *shared.lists.write().unwrap_or_else(|err| err.into_inner()) = lists.clone();
        let time = now();
        if time.saturating_sub(last_poll) > 120 {
            update_after = update_after.max(first_request(time));
        }
        let mut order = [0, 1];
        order.sort_unstable_by_key(|index| scheduled[*index]);
        for index in order {
            if scheduled[index].max(update_after) > now() || !shared.active.load(Ordering::Acquire)
            {
                continue;
            }
            let kind = ThreatType::ALL[index];
            let token = if reset[index] {
                ""
            } else {
                &lists[index].version_token
            };
            client.set_route(route_now(route));
            let updated = client
                .update(kind, token)
                .and_then(|diff| diff.apply(&lists[index], now()));
            if !shared.active.load(Ordering::Acquire) {
                return;
            }
            match updated {
                Ok(updated) => {
                    issues[index] = protocol::write(&paths[index], &updated).err();
                    scheduled[index] = updated.recommended_next_diff;
                    update_after = updated.minimum_next_diff;
                    reset[index] = false;
                    retries[index] = Backoff::default();
                    lists[index] = Arc::new(updated);
                    *shared.lists.write().unwrap_or_else(|err| err.into_inner()) = lists.clone();
                }
                Err(problem) => {
                    issues[index] = Some(problem);
                    reset[index] |= problem == Problem::Checksum;
                    scheduled[index] = retries[index].delay(now());
                    update_after = scheduled[index];
                }
            }
            *shared.issue.lock().unwrap_or_else(|err| err.into_inner()) =
                issues.into_iter().flatten().next();
        }
        last_poll = now();
        let wait = scheduled
            .into_iter()
            .min()
            .unwrap_or(time)
            .max(update_after)
            .saturating_sub(last_poll);
        if shared.active.load(Ordering::Acquire) {
            thread::park_timeout(Duration::from_secs(wait.clamp(1, 60)));
        }
    }
}

#[derive(Default)]
struct Backoff {
    seconds: u64,
}

impl Backoff {
    fn delay(&mut self, time: u64) -> u64 {
        self.seconds = (self.seconds * 2).clamp(INITIAL_BACKOFF, MAX_BACKOFF);
        time.saturating_add(self.seconds)
    }
}

type Cache = HashMap<(ThreatType, Vec<u8>), SearchResults>;

pub(super) fn lookups_worker(
    mut client: Client,
    route: &Mutex<ProxyRoute>,
    shared: &Shared,
    requests: Receiver<Lookup>,
    search_after: u64,
) {
    let mut cache = Cache::new();
    let mut backoff = Backoff::default();
    let mut retry_after = search_after;
    while let Ok(Lookup {
        candidates,
        result,
        deadline,
    }) = requests.recv()
    {
        if !shared.active.load(Ordering::Acquire) {
            return;
        }
        let mut searches = 0;
        let mut found = None;
        for (kind, prefix, hash) in candidates {
            if Instant::now() >= deadline {
                break;
            }
            let time = now();
            let key = (kind, prefix);
            let mut known = cache.get(&key).and_then(|entry| cached(entry, &hash, time));
            if known.is_none() && time >= retry_after && searches < MAX_CHECKS {
                if !shared.active.load(Ordering::Acquire) {
                    return;
                }
                searches += 1;
                client.set_route(route_now(route));
                match client.search(kind, &key.1) {
                    Ok(entry) => {
                        backoff = Backoff::default();
                        let checked_at = now();
                        retry_after = checked_at.saturating_add(entry.minimum_wait);
                        known = cached(&entry, &hash, checked_at);
                        if cache.len() >= MAX_CACHE_ENTRIES {
                            cache.retain(|_, entry| {
                                entry.negative_expires > time
                                    || entry.hits.iter().any(|(_, expires)| *expires > time)
                            });
                            if cache.len() >= MAX_CACHE_ENTRIES {
                                cache.clear();
                            }
                        }
                        cache.insert(key, entry);
                        *shared
                            .search_issue
                            .lock()
                            .unwrap_or_else(|err| err.into_inner()) = None;
                    }
                    Err(problem) => {
                        retry_after = backoff.delay(now());
                        *shared
                            .search_issue
                            .lock()
                            .unwrap_or_else(|err| err.into_inner()) = Some(problem);
                    }
                }
            }
            if let Some(Some(expires)) = known {
                found = Some(Match {
                    threat: kind.threat(),
                    expires,
                });
                break;
            }
        }
        if shared.active.load(Ordering::Acquire) {
            let _ = result.send(found);
        }
    }
}

/// A previously positive hash must be queried again once its own expiry passes,
/// even when the negative expiry for other full hashes with its prefix is later.
pub(super) fn cached(entry: &SearchResults, hash: &Hash, time: u64) -> Option<Option<u64>> {
    if let Some((_, expires)) = entry.hits.iter().find(|(known, _)| known == hash) {
        return (*expires > time).then_some(Some(*expires));
    }
    (entry.negative_expires > time).then_some(None)
}
