//! The agent's settings that are the whole app's: the models and run choices (`agent.json`), the
//! model key (`.env`) and OpenRouter's model list. Every window and every settings page share
//! them, and a count of changes tells the windows to draw them again.

mod catalog;
mod migration;
pub(crate) mod model_key;
mod provider;
pub(crate) mod spend;
pub(crate) mod subscription;

use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use browser_core::AgentSettings;
use zeroize::Zeroizing;

pub(crate) use catalog::CatalogModel;
pub(crate) use model_key::KeyProvider;
pub(crate) use provider::ProviderConfig;
pub(crate) use subscription::{Status as PlanStatus, Subscription, stop_calls_with};

#[derive(Clone)]
pub(crate) struct AgentHub(Arc<Shared>);

struct Shared {
    root: PathBuf,
    settings: Mutex<AgentSettings>,
    catalog: Mutex<catalog::Catalog>,
    plans: Mutex<Plans>,
    key_result: Mutex<Option<KeyResult>>,
    spend: Mutex<Spending>,
    revision: AtomicU64,
    writer: mpsc::Sender<Write>,
}

impl gpui::Global for AgentHub {}

enum Write {
    Settings(Box<AgentSettings>),
    Flush(mpsc::Sender<()>),
}

/// What the last Check and Keep or Remove came to, for the page that asked.
#[derive(Clone, Debug)]
pub(crate) struct KeyResult {
    pub request: String,
    pub ok: bool,
    pub message: String,
}

/// What the OpenRouter key has spent, when it was last asked, and whether it is being asked.
#[derive(Default)]
struct Spending {
    latest: Option<spend::Spend>,
    asked: Option<Instant>,
    asking: bool,
}

/// How long what the key spent is shown before it is asked again, while nothing ends.
const SPEND_FRESH: Duration = Duration::from_secs(120);

/// What the programs of the plans said when they were last asked.
struct Plans {
    states: Vec<(Subscription, PlanStatus)>,
    asked: bool,
    asking: bool,
}

impl Plans {
    fn new() -> Self {
        Self {
            states: Subscription::ALL
                .into_iter()
                .map(|plan| (plan, PlanStatus::Checking))
                .collect(),
            asked: false,
            asking: false,
        }
    }

    fn set(&mut self, plan: Subscription, status: PlanStatus) {
        if let Some((_, kept)) = self.states.iter_mut().find(|(known, _)| *known == plan) {
            *kept = status;
        }
    }
}

pub(crate) struct CatalogState {
    pub models: Arc<Vec<CatalogModel>>,
    pub loading: bool,
    pub failure: Option<String>,
    pub version: u64,
}

impl AgentHub {
    /// Opens the settings kept under `root`. The first launch that keeps them there takes what
    /// an earlier Sid kept in the last used profile and in `agent.toml`.
    pub(crate) fn open(root: &Path, last_used: u64) -> io::Result<Self> {
        let earlier = migration::Earlier::find(root);
        if let Some(earlier) = &earlier {
            earlier.move_keys(&root.join(".env"));
        }
        let (settings, first) = match AgentSettings::load(&root.join("agent.json")) {
            Ok(Some(settings)) => (settings, false),
            Ok(None) => (
                migration::first_settings(root, last_used, earlier.as_ref()),
                true,
            ),
            Err(error) => {
                eprintln!("Sid: could not read the agent settings: {error}");
                (AgentSettings::default(), false)
            }
        };
        let hub = Self::start(root, settings.clone())?;
        if first {
            hub.save(settings);
        }
        Ok(hub)
    }

    pub(crate) fn start(root: &Path, settings: AgentSettings) -> io::Result<Self> {
        let path = root.join("agent.json");
        let (writer, writes) = mpsc::channel::<Write>();
        thread::Builder::new()
            .name("sid-agent-settings".into())
            .spawn(move || {
                while let Ok(first) = writes.recv() {
                    let mut latest = None;
                    let mut waiting = Vec::new();
                    for write in std::iter::once(first).chain(writes.try_iter()) {
                        match write {
                            Write::Settings(settings) => latest = Some(*settings),
                            Write::Flush(done) => waiting.push(done),
                        }
                    }
                    if let Some(settings) = latest
                        && let Err(error) = settings.save(&path)
                    {
                        eprintln!("Sid: could not save the agent settings: {error}");
                    }
                    for done in waiting {
                        let _ = done.send(());
                    }
                }
            })?;
        Ok(Self(Arc::new(Shared {
            root: root.to_path_buf(),
            settings: Mutex::new(settings),
            catalog: Mutex::new(catalog::Catalog::read(&root.join("openrouter-models.json"))),
            plans: Mutex::new(Plans::new()),
            key_result: Mutex::new(None),
            spend: Mutex::new(Spending::default()),
            revision: AtomicU64::new(1),
            writer,
        })))
    }

    pub(crate) fn settings(&self) -> AgentSettings {
        lock(&self.0.settings).clone()
    }

    /// Changes the settings, and keeps them when anything changed.
    pub(crate) fn change(&self, change: impl FnOnce(&mut AgentSettings)) {
        let mut settings = lock(&self.0.settings);
        let before = settings.clone();
        change(&mut settings);
        if *settings != before {
            self.save(settings.clone());
            drop(settings);
            self.touch();
        }
    }

    fn save(&self, settings: AgentSettings) {
        if self
            .0
            .writer
            .send(Write::Settings(Box::new(settings)))
            .is_err()
        {
            eprintln!("Sid: could not save the agent settings.");
        }
    }

    /// Waits for the settings to reach the disk, before Sid quits.
    pub(crate) fn flush(&self) {
        let (done, wait) = mpsc::channel();
        if self.0.writer.send(Write::Flush(done)).is_ok() {
            let _ = wait.recv_timeout(Duration::from_secs(2));
        }
    }

    /// How many times anything shown of the agent's settings changed.
    pub(crate) fn revision(&self) -> u64 {
        self.0.revision.load(Ordering::Acquire)
    }

    pub(crate) fn touch(&self) {
        self.0.revision.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn root(&self) -> &Path {
        &self.0.root
    }

    pub(crate) fn env_file(&self) -> PathBuf {
        self.0.root.join(".env")
    }

    /// Each run's task, steps and pictures are kept here.
    pub(crate) fn runs_folder(&self) -> PathBuf {
        self.0.root.join("runs")
    }

    pub(crate) fn keys(&self) -> model_key::Kept {
        model_key::kept(&self.env_file())
    }

    /// What the agent runs on: a model server of the person's own when one is set, else the plan
    /// they chose, else a key.
    pub(crate) fn provider(&self) -> Result<ProviderConfig, String> {
        let settings = self.settings();
        if !settings.local_server.trim().is_empty() {
            return ProviderConfig::local(&settings.local_server);
        }
        if let Some(plan) = Subscription::from_key(&settings.subscription) {
            // A key the person keeps is not set aside for it: the plan runs the models, and the key checks the screen.
            return Ok(
                ProviderConfig::plan(plan).with_key(ProviderConfig::find(&self.env_file()).ok())
            );
        }
        ProviderConfig::find(&self.env_file())
    }

    /// The plan the agent's models run on: the one the person chose, unless a model server of their own takes every call.
    pub(crate) fn plan(&self) -> Option<Subscription> {
        let settings = self.settings();
        if !settings.local_server.trim().is_empty() {
            return None;
        }
        Subscription::from_key(&settings.subscription)
    }

    /// What each plan's program said when it was last asked.
    pub(crate) fn plans(&self) -> Vec<(Subscription, PlanStatus)> {
        lock(&self.0.plans).states.clone()
    }

    /// Asks the programs of the plans whether they are there and signed in, once per launch, or
    /// again when forced. The answer comes on a thread of its own, and the windows are told.
    pub(crate) fn refresh_plans(&self, force: bool) {
        {
            let mut plans = lock(&self.0.plans);
            if plans.asking || (!force && plans.asked) {
                return;
            }
            plans.asking = true;
            for plan in Subscription::ALL {
                plans.set(plan, PlanStatus::Checking);
            }
        }
        self.touch();
        let hub = self.clone();
        let spawned = thread::Builder::new()
            .name("sid-plan-status".into())
            .spawn(move || {
                for plan in Subscription::ALL {
                    let status = subscription::probe(plan);
                    lock(&hub.0.plans).set(plan, status);
                    hub.touch();
                }
                let mut plans = lock(&hub.0.plans);
                plans.asking = false;
                plans.asked = true;
                drop(plans);
                hub.touch();
            });
        if let Err(error) = spawned {
            let mut plans = lock(&self.0.plans);
            for plan in Subscription::ALL {
                plans.set(plan, PlanStatus::Failed(error.to_string()));
            }
            plans.asking = false;
            drop(plans);
            self.touch();
        }
    }

    pub(crate) fn key_result(&self) -> Option<KeyResult> {
        lock(&self.0.key_result).clone()
    }

    /// Checks a pasted key with its provider, and keeps it only when the provider takes it. The
    /// outcome is told to the page that sent `request`.
    pub(crate) fn keep_key(&self, provider: KeyProvider, key: Zeroizing<String>, request: String) {
        let hub = self.clone();
        let asked = request.clone();
        let spawned = thread::Builder::new()
            .name("sid-model-key".into())
            .spawn(move || {
                let title = provider.title();
                let outcome = model_key::check(&key, provider).and_then(|()| {
                    model_key::keep(Some(&key), provider, &hub.env_file()).map_err(|error| {
                        format!("The key works, but Sid's .env file could not be written: {error}")
                    })
                });
                let (ok, message) = match outcome {
                    Ok(()) => (
                        true,
                        format!(
                            "{title} took the key, and it is kept: {}.",
                            model_key::masked(&key)
                        ),
                    ),
                    Err(message) => (false, message),
                };
                hub.tell_key(asked, ok, message);
            });
        if let Err(error) = spawned {
            self.tell_key(
                request,
                false,
                format!("The key could not be checked: {error}"),
            );
        }
    }

    pub(crate) fn remove_key(&self, provider: KeyProvider, request: String) {
        let (ok, message) = match model_key::keep(None, provider, &self.env_file()) {
            Ok(()) => (
                true,
                format!(
                    "The {} key was taken out of Sid's .env file.",
                    provider.title()
                ),
            ),
            Err(error) => (
                false,
                format!("Sid's .env file could not be written: {error}"),
            ),
        };
        self.tell_key(request, ok, message);
    }

    fn tell_key(&self, request: String, ok: bool, message: String) {
        *lock(&self.0.key_result) = Some(KeyResult {
            request,
            ok,
            message,
        });
        self.touch();
    }

    pub(crate) fn catalog(&self) -> CatalogState {
        let catalog = lock(&self.0.catalog);
        CatalogState {
            models: catalog.models.clone(),
            loading: catalog.loading,
            failure: catalog.failure.clone(),
            version: catalog.version,
        }
    }

    /// Fetches OpenRouter's list once per launch, or again when forced.
    pub(crate) fn refresh_catalog(&self, force: bool) {
        {
            let mut catalog = lock(&self.0.catalog);
            if catalog.loading || (!force && catalog.fetched) {
                return;
            }
            catalog.loading = true;
        }
        self.touch();
        let hub = self.clone();
        let spawned = thread::Builder::new()
            .name("sid-model-list".into())
            .spawn(move || {
                let result = catalog::fetch(&hub.0.root.join("openrouter-models.json"));
                hub.take_catalog(result);
            });
        if let Err(error) = spawned {
            self.take_catalog(Err(error.to_string()));
        }
    }

    fn take_catalog(&self, result: Result<Vec<CatalogModel>, String>) {
        let mut catalog = lock(&self.0.catalog);
        catalog.loading = false;
        match result {
            Ok(models) => {
                catalog.models = Arc::new(models);
                catalog.failure = None;
                catalog.fetched = true;
                catalog.version += 1;
            }
            Err(failure) => catalog.failure = Some(failure),
        }
        drop(catalog);
        self.touch();
    }
}

impl AgentHub {
    /// What the OpenRouter key has spent, as OpenRouter last said; none without a key or before
    /// it answered.
    pub(crate) fn spend(&self) -> Option<spend::Spend> {
        lock(&self.0.spend).latest
    }

    /// Asks OpenRouter what the key has spent, after `wait` (OpenRouter counts a call a moment
    /// after it ends): when `force`, or when the last answer is older than two minutes. Nothing is
    /// asked without an OpenRouter key, and what was shown goes with the key.
    pub(crate) fn refresh_spend(&self, force: bool, wait: Duration) {
        let Some(key) = self
            .keys()
            .get(KeyProvider::OpenRouter)
            .map(|key| Zeroizing::new(key.to_owned()))
        else {
            let had = lock(&self.0.spend).latest.take().is_some();
            if had {
                self.touch();
            }
            return;
        };
        {
            let mut spending = lock(&self.0.spend);
            let fresh = spending
                .asked
                .is_some_and(|asked| asked.elapsed() < SPEND_FRESH);
            if spending.asking || (!force && fresh) {
                return;
            }
            spending.asking = true;
            spending.asked = Some(Instant::now());
        }
        let hub = self.clone();
        let spawned = thread::Builder::new()
            .name("sid-openrouter-spend".into())
            .spawn(move || {
                thread::sleep(wait);
                let answer = spend::fetch(&key);
                let mut spending = lock(&hub.0.spend);
                spending.asking = false;
                match answer {
                    Ok(spend) => spending.latest = Some(spend),
                    Err(error) => eprintln!("Sid: what the OpenRouter key spent: {error}"),
                }
                drop(spending);
                hub.touch();
            });
        if spawned.is_err() {
            lock(&self.0.spend).asking = false;
        }
    }
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(|error| error.into_inner())
}

#[cfg(test)]
mod tests;
