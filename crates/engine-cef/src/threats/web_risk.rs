//! Optional, per-profile Web Risk Update API. A URL is hashed locally and only prefixes
//! found in a downloaded list can reach the server. Private contexts never get a handle.

mod protocol;
mod provider;
mod workers;

use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::Ordering,
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};

use browser_core::{Threat, threat_expressions};
use ring::digest::{SHA256, digest};
use zeroize::Zeroizing;

use crate::ProxyRoute;
use protocol::List;
use provider::{Lookup, Provider, Shared};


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
#[cfg(test)]
mod tests;
