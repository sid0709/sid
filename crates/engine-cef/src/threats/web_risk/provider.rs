//! The provider of one profile: the shared state and the two worker threads it starts.

use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex, RwLock,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
    },
    thread,
    time::Instant,
};

use zeroize::Zeroizing;

use super::protocol::{Client, List};
use super::workers::{first_request, list_worker, lookups_worker, now};
use super::{Candidate, Match, Problem, Status};
use crate::ProxyRoute;

pub(super) struct Lookup {
    pub(super) candidates: Vec<Candidate>,
    pub(super) result: mpsc::Sender<Option<Match>>,
    pub(super) deadline: Instant,
}

pub(super) struct Shared {
    pub(super) active: AtomicBool,
    pub(super) delivery: Mutex<()>,
    pub(super) lists: RwLock<[Arc<List>; 2]>,
    pub(super) issue: Mutex<Option<Problem>>,
    pub(super) search_issue: Mutex<Option<Problem>>,
}

impl Shared {
    pub(super) fn new() -> Self {
        Self {
            active: AtomicBool::new(true),
            delivery: Mutex::new(()),
            lists: RwLock::new([Arc::default(), Arc::default()]),
            issue: Mutex::new(None),
            search_issue: Mutex::new(None),
        }
    }

    pub(super) fn stop(&self) {
        let _delivery = self.delivery.lock().unwrap_or_else(|err| err.into_inner());
        self.active.store(false, Ordering::Release);
    }
}

pub(super) struct Provider {
    pub(super) shared: Arc<Shared>,
    pub(super) lookups: SyncSender<Lookup>,
    updater: thread::Thread,
}

impl Provider {
    pub(super) fn start(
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

    pub(super) fn status(&self) -> Status {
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
