//! Optional, per-profile Web Risk Update API. A URL is hashed locally and only prefixes
//! found in a downloaded list can reach the server. Private contexts never get a handle.

mod protocol;

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SyncSender, TryRecvError},
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use browser_core::{Threat, threat_expressions};
use ring::digest::{SHA256, digest};
use zeroize::Zeroizing;

use crate::ProxyRoute;
use protocol::{Client, List, SearchResults};

type Hash = [u8; 32];
type Candidate = (ThreatType, Vec<u8>, Hash);
const MAX_CACHE_ENTRIES: usize = 4096;
const MAX_CHECKS: usize = 4;
const INITIAL_BACKOFF: u64 = 60;
const MAX_BACKOFF: u64 = 60 * 60;
pub(super) const NAVIGATION_TIMEOUT: Duration = Duration::from_millis(2500);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
enum ThreatType {
    Malware,
    SocialEngineering,
}

impl ThreatType {
    const ALL: [Self; 2] = [Self::Malware, Self::SocialEngineering];

    fn key(self) -> &'static str {
        match self {
            Self::Malware => "MALWARE",
            Self::SocialEngineering => "SOCIAL_ENGINEERING",
        }
    }

    fn file(self) -> &'static str {
        match self {
            Self::Malware => "malware.json",
            Self::SocialEngineering => "social-engineering.json",
        }
    }

    fn threat(self) -> Threat {
        match self {
            Self::Malware => Threat::Malware,
            Self::SocialEngineering => Threat::Phishing,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Keychain,
    Network,
    Credentials,
    Quota,
    Response,
    Checksum,
    Storage,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Off,
    Loading,
    Updating,
    Ready,
    Error(Problem),
}

struct Profile {
    initialized: bool,
    configuring: bool,
    provider: Option<Provider>,
    problem: Option<Problem>,
}

impl Profile {
    fn new() -> Self {
        Self {
            initialized: false,
            configuring: false,
            provider: None,
            problem: None,
        }
    }
}

/// Shared by the regular windows of one profile. Keychain I/O is performed by the app.
#[derive(Clone)]
pub struct WebRisk {
    profile: Arc<Mutex<Profile>>,
    route: Arc<Mutex<ProxyRoute>>,
}

impl WebRisk {
    pub(crate) fn new(route: Arc<Mutex<ProxyRoute>>) -> Self {
        Self {
            profile: Arc::new(Mutex::new(Profile::new())),
            route,
        }
    }

    pub fn status(&self) -> Status {
        let profile = self.profile.lock().unwrap_or_else(|err| err.into_inner());
        if profile.configuring {
            return Status::Loading;
        }
        if let Some(problem) = profile.problem {
            return Status::Error(problem);
        }
        profile
            .provider
            .as_ref()
            .map_or(Status::Off, Provider::status)
    }

    pub fn has_key(&self) -> bool {
        self.profile
            .lock()
            .unwrap_or_else(|err| err.into_inner())
            .provider
            .is_some()
    }

    /// Claim the startup keychain read, or serialize a user's change with that read.
    pub fn begin_configuration(&self, startup: bool) -> bool {
        let mut profile = self.profile.lock().unwrap_or_else(|err| err.into_inner());
        if profile.configuring || (startup && profile.initialized) {
            return false;
        }
        profile.configuring = true;
        true
    }

    /// Called after reading, setting or deleting the key in the OS credential store.
    /// A failed write leaves the previous provider in place.
    pub fn finish_configuration(
        &self,
        folder: PathBuf,
        key: Result<Option<Zeroizing<String>>, Problem>,
    ) -> Result<(), Problem> {
        let provider = key.and_then(|key| {
            key.map(|key| Provider::start(key, folder.join("WebRisk"), self.route.clone()))
                .transpose()
        });
        let mut profile = self.profile.lock().unwrap_or_else(|err| err.into_inner());
        profile.configuring = false;
        profile.initialized = true;
        profile.problem = provider.as_ref().err().copied();
        match provider {
            Ok(provider) => {
                profile.provider = provider;
                Ok(())
            }
            Err(problem) => Err(problem),
        }
    }

    pub(super) fn look_up(&self, address: &str) -> Option<Pending> {
        let profile = self.profile.lock().ok()?;
        let provider = profile.provider.as_ref()?;
        let shared = provider.shared.clone();
        let lists = shared.lists.read().ok()?.clone();
        drop(profile);
        if lists.iter().all(|list| list.prefixes.is_empty()) {
            return None;
        }
        let candidates = candidates(address, &lists);
        if candidates.is_empty() {
            return None;
        }
        // The key may have been removed while hashing. Never send on an old provider.
        let profile = self.profile.lock().ok()?;
        let provider = profile.provider.as_ref()?;
        if !Arc::ptr_eq(&shared, &provider.shared) {
            return None;
        }
        let (result, receiver) = mpsc::channel();
        let deadline = Instant::now() + NAVIGATION_TIMEOUT;
        provider
            .lookups
            .try_send(Lookup {
                candidates,
                result,
                deadline,
            })
            .ok()?;
        Some(Pending {
            receiver: Mutex::new(receiver),
            shared,
        })
    }
}

fn candidates(address: &str, lists: &[Arc<List>; 2]) -> Vec<Candidate> {
    let mut result = Vec::new();
    for expression in threat_expressions(address) {
        let hash: Hash = digest(&SHA256, expression.as_bytes())
            .as_ref()
            .try_into()
            .expect("SHA-256 is 32 bytes");
        let first = &hash[..4];
        for (index, kind) in ThreatType::ALL.into_iter().enumerate() {
            let prefixes = &lists[index].prefixes;
            let start = prefixes.partition_point(|prefix| &prefix[..4] < first);
            for prefix in prefixes[start..].iter().take_while(|p| &p[..4] == first) {
                if hash.starts_with(prefix) {
                    result.push((kind, prefix.to_vec(), hash));
                }
            }
        }
    }
    result
}

#[derive(Clone, Copy)]
pub(super) struct Match {
    pub(super) threat: Threat,
    pub(super) expires: u64,
}

pub(super) struct Pending {
    receiver: Mutex<Receiver<Option<Match>>>,
    shared: Arc<Shared>,
}

impl Pending {
    pub(super) fn poll(&self) -> Result<Option<Match>, TryRecvError> {
        if !self.shared.active.load(Ordering::Acquire) {
            return Ok(None);
        }
        self.receiver
            .lock()
            .map_err(|_| TryRecvError::Disconnected)?
            .try_recv()
    }

    /// Recheck after polling and order warning publication against provider shutdown.
    pub(super) fn deliver(&self, publish: impl FnOnce() -> bool) -> bool {
        let _delivery = self
            .shared
            .delivery
            .lock()
            .unwrap_or_else(|err| err.into_inner());
        self.shared.active.load(Ordering::Acquire) && publish()
    }
}

struct Lookup {
    candidates: Vec<Candidate>,
    result: mpsc::Sender<Option<Match>>,
    deadline: Instant,
}

struct Shared {
    active: AtomicBool,
    delivery: Mutex<()>,
    lists: RwLock<[Arc<List>; 2]>,
    issue: Mutex<Option<Problem>>,
    search_issue: Mutex<Option<Problem>>,
}

impl Shared {
    fn new() -> Self {
        Self {
            active: AtomicBool::new(true),
            delivery: Mutex::new(()),
            lists: RwLock::new([Arc::default(), Arc::default()]),
            issue: Mutex::new(None),
            search_issue: Mutex::new(None),
        }
    }

    fn stop(&self) {
        let _delivery = self.delivery.lock().unwrap_or_else(|err| err.into_inner());
        self.active.store(false, Ordering::Release);
    }
}

struct Provider {
    shared: Arc<Shared>,
    lookups: SyncSender<Lookup>,
    updater: thread::Thread,
}

impl Provider {
    fn start(
        key: Zeroizing<String>,
        folder: PathBuf,
        route: Arc<Mutex<ProxyRoute>>,
    ) -> Result<Self, Problem> {
        let shared = Arc::new(Shared::new());
        let (lookups, requests) = mpsc::sync_channel(16);
        let searching = shared.clone();
        let search_route = route.clone();
        let search_key = key.clone();
        let first_request = first_request(now());
        thread::Builder::new()
            .name("sid-web-risk-lookup".into())
            .spawn(move || {
                lookups_worker(
                    Client::new(search_key),
                    &search_route,
                    &searching,
                    requests,
                    first_request,
                )
            })
            .map_err(|_| Problem::Storage)?;
        let updating = shared.clone();
        let worker = thread::Builder::new()
            .name("sid-web-risk-lists".into())
            .spawn(move || list_worker(Client::new(key), &route, &updating, folder, first_request))
            .map_err(|_| Problem::Storage)?;
        Ok(Self {
            shared,
            lookups,
            updater: worker.thread().clone(),
        })
    }

    fn status(&self) -> Status {
        if let Some(problem) = *self
            .shared
            .issue
            .lock()
            .unwrap_or_else(|err| err.into_inner())
        {
            return Status::Error(problem);
        }
        if let Some(problem) = *self
            .shared
            .search_issue
            .lock()
            .unwrap_or_else(|err| err.into_inner())
        {
            return Status::Error(problem);
        }
        let lists = self
            .shared
            .lists
            .read()
            .unwrap_or_else(|err| err.into_inner());
        if lists.iter().all(|list| !list.version_token.is_empty()) {
            Status::Ready
        } else {
            Status::Updating
        }
    }
}

impl Drop for Provider {
    fn drop(&mut self) {
        self.shared.stop();
        self.updater.unpark();
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs())
}

fn route_now(route: &Mutex<ProxyRoute>) -> ProxyRoute {
    *route.lock().unwrap_or_else(|err| err.into_inner())
}

fn first_request(time: u64) -> u64 {
    time.saturating_add(u64::from(getrandom::u32().unwrap_or(30) % 61))
}

fn list_worker(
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

fn lookups_worker(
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
fn cached(entry: &SearchResults, hash: &Hash, time: u64) -> Option<Option<u64>> {
    if let Some((_, expires)) = entry.hits.iter().find(|(known, _)| known == hash) {
        return (*expires > time).then_some(Some(*expires));
    }
    (entry.negative_expires > time).then_some(None)
}

#[cfg(test)]
mod tests;
