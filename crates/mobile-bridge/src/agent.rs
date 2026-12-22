//! The phones' agent (docs/agent-core.md H4.2): the person's missions as the harness runs them
//! (`sid_harness::mission::runs`), each run on a thread of its own over the app's web view
//! (`MobilePage`). The app sends what the person does (`MobileIntent`), is told of each change
//! (`MobileAgentListener`), and draws a mission as the harness keeps it (`MobileMission`, made once
//! for both apps). The runs use the person's model key; the phones keep no vault yet, so an answer
//! goes to the run and is not kept (`sid_harness::mission::Unkept`).

mod intent;
#[cfg(test)]
mod own_server;
mod page;
#[cfg(test)]
mod tests;
mod view;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
};

use serde_json::Value;
use sid_harness::{
    browse::{Pace, Preview, Previews, Tab},
    chat::Chat,
    conduct::{
        Job, KeyClients, KeyProvider, RunBrowser, RunHost,
        options::{DEFAULT_FACTS, Models, RunOptions},
        toolbox::{AppCall, DataAsk, SiteAsk, ToolHost, Toolbox},
    },
    mission::{
        MissionEvent, MissionHost, MissionListener, MissionStore, Teller, Unkept,
        runs::{Platform, Runs},
    },
    profile::Profile,
    task::Mode,
};

use intent::{MobileIntent, MobileSent};
use page::{ForeignPage, MobilePage};
use view::MobileMission;

/// What went wrong.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Error)]
pub enum AgentError {
    /// No mission has that id.
    NoMission,
    Failed {
        reason: String,
    },
}

impl std::fmt::Display for AgentError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoMission => formatter.write_str("no such mission"),
            Self::Failed { reason } => formatter.write_str(reason),
        }
    }
}

impl std::error::Error for AgentError {}

/// The provider of the person's model key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileKeyProvider {
    OpenRouter,
    OpenAi,
}

/// What the person set for the agent. It holds the key, so it is never written out.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct MobileAgentSettings {
    pub provider: MobileKeyProvider,
    pub key: String,
    /// A model server of the person's own that speaks OpenAI's API, which takes every call.
    pub server: Option<String>,
    /// The model that drives the page; blank for Sid's default (`default_agent_model`).
    pub driving_model: String,
    /// The model of the quick decisions: the route a request takes, the checks of the screen; blank
    /// for the provider's own.
    pub decision_model: String,
    /// The language answers are written in, by name; empty for the one the person writes in.
    pub language: String,
}

/// The model that drives the page when the person chose none, as Sid's desktop has it.
#[uniffi::export]
pub fn default_agent_model() -> String {
    browser_core::DEFAULT_AGENT_MODEL.to_owned()
}

/// The page the person has open, as the app shows it.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobilePageInView {
    pub address: String,
    pub title: String,
}

/// Told of each change of a mission, on the thread that made it: it hands the news to the app's
/// main thread, and never sends or reads the agent on the thread it is told on.
#[uniffi::export(with_foreign)]
pub trait MobileAgentListener: Send + Sync {
    /// Mission `mission` changed; `seq` is the number of its change.
    fn changed(&self, mission: String, seq: u64);
}

/// What the agent asks of the app, besides its web view.
#[uniffi::export(with_foreign)]
pub trait MobileAgentApp: Send + Sync {
    /// The page the person has open.
    fn page_in_view(&self) -> Option<MobilePageInView>;
    /// The preview of mission `mission`'s tab: the picture its run's last look took (a JPEG or PNG), for the mission's
    /// card (docs/full-agent-harness.md). Told from the run's thread, once a look.
    fn preview(&self, mission: String, picture: Vec<u8>);
}

/// The agent of the app: its missions, and the runs going on in them.
#[derive(uniffi::Object)]
pub struct MobileAgent {
    runs: Runs,
    phone: Arc<Phone>,
}

#[uniffi::export]
impl MobileAgent {
    /// The agent keeping its missions in `folder`, working on the app's web view `page`.
    #[uniffi::constructor]
    pub fn new(
        folder: String,
        settings: MobileAgentSettings,
        page: Arc<dyn MobilePage>,
        app: Arc<dyn MobileAgentApp>,
    ) -> Arc<Self> {
        let folder = PathBuf::from(folder);
        let phone = Arc::new(Phone {
            settings: Mutex::new(settings),
            page,
            app,
            runs: folder.join("runs"),
        });
        let host = MissionHost::new(Some(MissionStore::new(folder.join("missions"))));
        Arc::new(Self {
            runs: Runs::new(host, phone.clone()),
            phone,
        })
    }

    /// What the person set; runs begun from now on use it.
    pub fn set_settings(&self, settings: MobileAgentSettings) {
        *lock(&self.phone.settings) = settings;
    }

    pub fn listen(&self, listener: Arc<dyn MobileAgentListener>) {
        self.runs.host().listen(Box::new(Listener(listener)));
    }

    /// A new, empty mission, and its id.
    pub fn open(&self) -> String {
        self.runs.host().open()
    }

    /// Takes up mission `id` as it was kept. Whether there was one.
    pub fn restore(&self, id: String) -> Result<bool, AgentError> {
        self.runs
            .host()
            .restore(&id)
            .map_err(|reason| AgentError::Failed { reason })
    }

    /// The missions kept in the app's folder, most recently changed first, at most `limit` of them:
    /// each is taken up with `restore` before it is drawn.
    pub fn kept(&self, limit: u32) -> Vec<String> {
        self.runs
            .host()
            .store()
            .map(|store| {
                store
                    .list()
                    .into_iter()
                    .take(limit as usize)
                    .map(|summary| summary.id)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Mission `id` as the screens draw it.
    pub fn mission(&self, id: String) -> Result<MobileMission, AgentError> {
        self.runs
            .host()
            .snapshot(&id)
            .map(|snapshot| view::mission(&id, snapshot))
            .ok_or(AgentError::NoMission)
    }

    /// What the person did in mission `id`, carried out.
    pub fn send(&self, id: String, intent: MobileIntent) -> Result<MobileSent, AgentError> {
        self.runs
            .send(&id, intent.into(), &mut Unkept)
            .map(|effects| (&effects).into())
            .ok_or(AgentError::NoMission)
    }

    /// Whether a run of mission `id` goes on.
    pub fn running(&self, id: String) -> bool {
        self.runs.running(&id)
    }
}

/// The app's listener, as the missions' host tells it.
struct Listener(Arc<dyn MobileAgentListener>);

impl MissionListener for Listener {
    fn changed(&self, mission: &str, event: &MissionEvent) {
        self.0.changed(mission.to_owned(), event.seq);
    }
}

/// The phone as the harness's runs ask it.
struct Phone {
    settings: Mutex<MobileAgentSettings>,
    page: Arc<dyn MobilePage>,
    app: Arc<dyn MobileAgentApp>,
    /// The folder the folders of the runs are in.
    runs: PathBuf,
}

impl Platform for Phone {
    fn job(&self, goal: &str, chat: Chat) -> Result<Job, String> {
        let settings = lock(&self.settings).clone();
        if settings.key.trim().is_empty() && settings.server.is_none() {
            return Err("Add a model key in Settings to use the agent.".into());
        }
        let provider = match settings.provider {
            MobileKeyProvider::OpenRouter => KeyProvider::OpenRouter,
            MobileKeyProvider::OpenAi => KeyProvider::OpenAi,
        };
        let (mut tools, mut catalog) = Toolbox::new(None, Box::new(PhoneTools));
        catalog.push(tools.with_clock());
        // A blank driving model is Sid's default on every platform, and on a key of OpenAI's the one Sid has for it.
        let driving = match (settings.driving_model.trim(), &settings.server) {
            ("", None) if settings.provider == MobileKeyProvider::OpenAi => browser_core::OPENAI_AGENT_MODEL.to_owned(),
            ("", _) => browser_core::DEFAULT_AGENT_MODEL.to_owned(),
            _ => settings.driving_model,
        };
        // A server of the person's own has no provider's decision model: with none named, its driving model decides.
        let decider = if settings.server.is_some() && settings.decision_model.trim().is_empty() {
            driving.clone()
        } else {
            settings.decision_model
        };
        Ok(Job {
            goal: goal.to_owned(),
            chat,
            options: RunOptions {
                clients: Arc::new(KeyClients::new(provider, settings.key, settings.server)),
                models: Models {
                    driving,
                    decider,
                    ..Models::default()
                },
                read_only: false,
                decides: false,
                // The iPhone has no choice of how much the person takes part yet: Ask first.
                steps: false,
                // The default of Sid's settings on every platform (`browser_core`'s view).
                mode: Mode::Hybrid,
                language: settings.language,
                download_folder: None,
                profile: Profile::new(DEFAULT_FACTS),
                resources: Vec::new(),
                // The phone has no list of skills to turn on: a run is given the skills that work with the
                // person's signed-in session (`sid_harness::skillset`), whose functions read their sites with no tab.
                skills: sid_harness::skillset::SKILLS.iter().filter_map(|skill| sid_harness::skill::built_in(skill.name)).collect(),
                unattended: None,
                keeping: None,
                key_values: None,
            },
            tools: Box::new(tools),
            catalog,
            runs: self.runs.clone(),
            grants: None,
            files: Vec::new(),
        })
    }

    fn host(&self, mission: &str, pace: Pace, teller: Teller) -> Box<dyn RunHost> {
        Box::new(PhoneHost {
            page: self.page.clone(),
            app: self.app.clone(),
            mission: mission.to_owned(),
            pace,
            teller,
        })
    }
}

/// The phone as a run asks it: the page in view, and the run's browser on the app's web view.
struct PhoneHost {
    page: Arc<dyn MobilePage>,
    app: Arc<dyn MobileAgentApp>,
    /// The mission the run is for, which its previews are of.
    mission: String,
    /// The run's stop, and the person's hand on its tab.
    pace: Pace,
    teller: Teller,
}

impl RunHost for PhoneHost {
    fn page_in_view(&self) -> Option<(String, String)> {
        self.app
            .page_in_view()
            .map(|page| (page.address, page.title))
    }

    fn browser(&self, tabs: bool, read_only: bool) -> Box<dyn RunBrowser> {
        Box::new(
            Tab::new(
                Box::new(ForeignPage(self.page.clone())),
                self.pace.clone(),
                self.teller.clone(),
            )
            .with_tabs(tabs)
            .reading_only(read_only)
            .with_previews(Some(previews(self.app.clone(), self.mission.clone()))),
        )
    }

    fn on_sites(&self, sites: &[String], address: &str) -> bool {
        browser_core::address_allowed(sites, address)
    }
}

/// Where the previews of the run's tab go: to the app, as the picture's own bytes, for the mission's card.
fn previews(app: Arc<dyn MobileAgentApp>, mission: String) -> Previews {
    Arc::new(move |preview: Preview| {
        if let Some(picture) = picture_bytes(&preview.picture) {
            app.preview(mission.clone(), picture);
        }
    })
}

/// The bytes of a picture written as a data URL; none when it is not one.
fn picture_bytes(picture: &str) -> Option<Vec<u8>> {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    let (_, data) = picture.split_once(";base64,")?;
    STANDARD.decode(data).ok()
}

/// The phone's tools: the clock only, so far.
struct PhoneTools;

impl ToolHost for PhoneTools {
    fn page_address(&self) -> Option<String> {
        None
    }

    fn site(&self, _ask: SiteAsk) -> Result<Value, String> {
        Err("The site's tools are not here yet.".into())
    }

    fn browser_data(&self, _ask: DataAsk) -> Result<Value, String> {
        Err("The browser's history and bookmarks are not here yet.".into())
    }

    fn app(&self, _call: AppCall) -> Result<String, String> {
        Err("No app is connected here yet.".into())
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}
