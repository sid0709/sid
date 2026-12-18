mod agent;
mod data_range;
pub(crate) use data_range::OPTIONS as DATA_RANGES;
mod mutations;
mod opened;
mod operations;

pub(crate) use agent::{AgentRequest, AgentView, plan_detail};
pub(crate) use operations::{
    ControlAction, Operation, RoutineAction, ScheduleAction, Transfer, date_text, time_text,
};
mod context_documents;
mod frame;
mod locked;
mod probe;
mod response;
mod settings;
mod snapshot;
mod warning;

pub(crate) use probe::{
    Answer as ProbeAnswer, FORMATS as PROBED_FORMATS, RENDERING as PROBED_RENDERING,
};
pub(crate) use snapshot::PageSnapshot;
use snapshot::snapshot;

/// The settings of a profile, as the tests of the pages drawn in GPUI read them.
#[cfg(test)]
pub(crate) fn snapshot_for_tests(profile: &browser_core::Profile) -> PageSnapshot {
    snapshot(profile, false, "", "", false, true)
}

use std::sync::{Arc, Mutex, MutexGuard};

use browser_core::{
    BookmarkBar, BrowserPreferences, Profile, SearchEngine, SitePreferences, Theme,
};
use engine_cef::Engine;

use crate::agent_settings::AgentHub;

pub(crate) const SID_VERSION: &str = env!("CARGO_PKG_VERSION");
// Match the Chromium and CEF runtime in third_party/cef/manifest.toml.
pub(crate) const CHROMIUM_VERSION: &str = "158.0.8127.108";
pub(crate) const CEF_VERSION: &str = "158.0.7";

/// What Settings > Command Line shows of other programs using Sid.
#[derive(Clone, Debug, Default)]
pub(crate) struct ControlView {
    /// Whether this platform has it at all.
    pub available: bool,
    pub enabled: bool,
    /// Programs always allowed: name, path, since.
    pub programs: Vec<(String, String, String)>,
    /// Programs connected now, by name.
    pub connected: Vec<String>,
    pub failure: Option<String>,
}

pub(crate) struct PageUpdate {
    pub theme: Theme,
    pub agent_panel_left: bool,
    pub show_download_button: bool,
    pub show_home_button: bool,
    pub accent: Option<u32>,
    pub open_profiles: bool,
    pub search_engine: SearchEngine,
    pub restore_session: bool,
    pub site: SitePreferences,
    pub preferences: BrowserPreferences,
    pub operations: Vec<Operation>,
    pub bookmark_bar: BookmarkBar,
    pub show_full_urls: bool,
    pub horizontal_tabs: bool,
    pub hide_tabs: bool,
    pub start_color: usize,
    pub start_clock: bool,
    pub start_greeting: bool,
    pub start_shortcuts: bool,
    pub agent_open: bool,
}

struct State {
    snapshot: PageSnapshot,
    context_documents: context_documents::Documents,
    pending: bool,
    open_profiles: bool,
    operations: Vec<Operation>,
    private_requested: bool,
    /// The agent's settings, which every window shares.
    hub: AgentHub,
    incognito: bool,
    /// Whether this window has a run on.
    agent_running: bool,
    agent_requests: Vec<AgentRequest>,
    vault_requests: Vec<crate::vault::Asked>,
    /// The Diary page was asked for since the window last looked: today's summary is due.
    diary_opened: bool,
    /// Connected Apps was asked for since the window last looked: the sign-ins are checked.
    connect_opened: bool,
    download_drag: Option<(u32, std::time::Instant)>,
    /// When the snapshot was last taken, and whether a render of the window put one off since.
    published_at: Option<std::time::Instant>,
    publish_put_off: bool,
}

/// How often a render of the window takes the snapshot (`render_takes_snapshot`). A window draws
/// again whenever anything on it changes (an extension's badge counting what it blocks redraws the
/// toolbar many times a second), and the snapshot reads the whole profile; what the pages show
/// does not need it more often. The changes the pages act on publish at once themselves.
const RENDER_SNAPSHOT_EVERY: std::time::Duration = std::time::Duration::from_millis(500);

/// The pages of a window: their state, and what Settings drawn in GPUI reads while it is drawn.
/// That is drawn with the state locked (`with_snapshot`), so it is kept apart from it, each in a
/// hold of its own (`locked.rs`).
#[derive(Clone)]
pub(crate) struct Pages {
    state: Arc<Mutex<State>>,
    /// The agent's settings, which every window shares, and whether this window is a private one.
    hub: AgentHub,
    incognito: bool,
    /// What the page behind Graphics and Media codecs told of the engine.
    probes: Arc<Mutex<probe::Answers>>,
}

pub(crate) struct ProfileInfo<'a> {
    pub name: &'a str,
    pub path: &'a str,
    pub id: Option<u64>,
    pub profiles: &'a [browser_core::ProfileIdentity],
}

impl Pages {
    pub(crate) fn new(
        engine: &mut Engine,
        hub: AgentHub,
        profile: &Profile,
        guest: bool,
        incognito: bool,
        system_light: bool,
    ) -> Self {
        let pages = Self::stand(hub, profile, guest, incognito, system_light);
        pages.lock().snapshot.web_risk = engine.web_risk();
        let provider = pages.clone();
        engine.set_internal_pages(move |request| provider.respond(request));
        pages
    }

    /// The pages of a window, before the engine is told to ask them.
    fn stand(
        hub: AgentHub,
        profile: &Profile,
        guest: bool,
        incognito: bool,
        system_light: bool,
    ) -> Self {
        let state = State {
            snapshot: snapshot(
                profile,
                false,
                "Guest",
                "Guest session",
                guest,
                system_light,
            ),
            context_documents: context_documents::Documents::default(),
            pending: false,
            open_profiles: false,
            operations: Vec::new(),
            private_requested: false,
            hub: hub.clone(),
            incognito,
            agent_running: false,
            agent_requests: Vec::new(),
            vault_requests: Vec::new(),
            diary_opened: false,
            connect_opened: false,
            download_drag: None,
            published_at: None,
            publish_put_off: false,
        };
        Self {
            state: Arc::new(Mutex::new(state)),
            hub,
            incognito,
            probes: Arc::default(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn publish(
        &self,
        profile: &Profile,
        agent_open: bool,
        profile_info: ProfileInfo<'_>,
        system_light: bool,
        tabs: &browser_core::Tabs,
        graphics: (bool, bool),
        secure_dns: Option<browser_core::SecureDns>,
        runtime: browser_core::RuntimePreferences,
        policy: crate::app::policy::PolicySource,
        energy_saver: Option<engine_cef::EnergySaver>,
    ) {
        let mut state = self.lock();
        state.published_at = Some(std::time::Instant::now());
        state.publish_put_off = false;
        state.snapshot.system_light = system_light;
        if !state.pending {
            let status = state.snapshot.status.take();
            let connect_found = state.snapshot.connect_found.take();
            let default_browser = state.snapshot.default_browser;
            let records = std::mem::take(&mut state.snapshot.private_rows);
            let vault = state.snapshot.vault.take();
            let folder = state.snapshot.folder.take();
            let tasks = std::mem::take(&mut state.snapshot.tasks);
            let tasks_at = state.snapshot.tasks_at;
            let web_risk = state.snapshot.web_risk.take();
            state.snapshot = snapshot(
                profile,
                agent_open,
                profile_info.name,
                profile_info.path,
                state.snapshot.guest,
                system_light,
            );
            state.snapshot.status = status;
            state.snapshot.private_rows = records;
            state.snapshot.vault = vault;
            state.snapshot.folder = folder;
            state.snapshot.tasks = tasks;
            state.snapshot.tasks_at = tasks_at;
            state.snapshot.web_risk = web_risk;
            state.snapshot.connect_found = connect_found;
            state.snapshot.default_browser = default_browser;
            state.snapshot.graphics = graphics;
            state.snapshot.secure_dns = secure_dns;
            state.snapshot.energy_saver = energy_saver;
            state.snapshot.exclude_from_capture = runtime.exclude_from_capture;
            state.snapshot.background_apps = runtime.background_apps;
            state.snapshot.ui_language = runtime.ui_language;
            state.snapshot.block_autoplay = runtime.block_autoplay;
            state.snapshot.js_heap_limit_mb = runtime.js_heap_limit_mb;
            state.snapshot.runtime_style = runtime.runtime_style;
            state.snapshot.reduce_motion = runtime.reduce_motion;
            state.snapshot.policy = policy;
            state.snapshot.profile_id = profile_info.id;
            if !state.snapshot.guest {
                state.snapshot.profiles = profile_info.profiles.to_vec();
            }
            state.snapshot.tabs = tabs
                .iter()
                .map(|tab| (tab.label().into(), tab.address.clone()))
                .collect();
        }
    }

    pub(crate) fn set_shields(&self, shields: crate::app::shields::View) {
        self.lock().snapshot.shields = shields;
    }

    pub(crate) fn set_history_index_size(&self, bytes: u64) {
        self.lock().snapshot.history_index_bytes = bytes;
    }

    /// The rows of Chromium's task manager, for the task manager page.
    pub(crate) fn set_tasks(&self, tasks: Vec<engine_cef::BrowserTask>) {
        let mut state = self.lock();
        state.snapshot.tasks = tasks;
        state.snapshot.tasks_at = Some(std::time::Instant::now());
    }

    /// What the engine told of one thing it was asked (`probe.rs`): none until it did.
    pub(crate) fn probe(&self, name: &str) -> Option<ProbeAnswer> {
        self.probes().get(name)
    }

    /// Whether an answer came since this was last called.
    pub(crate) fn take_probed(&self) -> bool {
        self.probes().take_fresh()
    }

    fn probes(&self) -> MutexGuard<'_, probe::Answers> {
        self.probes
            .lock()
            .unwrap_or_else(|error| error.into_inner())
    }

    /// Whether the task manager page's rows are older than `age`, or were never read.
    pub(crate) fn tasks_older_than(&self, age: std::time::Duration) -> bool {
        self.lock()
            .snapshot
            .tasks_at
            .is_none_or(|at| at.elapsed() >= age)
    }

    pub(crate) fn set_shield_report(&self, report: browser_core::ShieldReport) {
        self.lock().snapshot.shield_report = report;
    }

    pub(crate) fn set_control(&self, control: ControlView) {
        self.lock().snapshot.control = control;
    }

    pub(crate) fn set_account(&self, account: Option<crate::app::account::View>) {
        self.lock().snapshot.account = account;
    }

    /// What About says of updates, as the app knows it now.
    pub(crate) fn set_update(&self, update: crate::update::Notice) {
        self.lock().snapshot.update = update;
    }

    pub(crate) fn set_crash_reports(&self, view: crate::app::crash_reports::View) {
        self.lock().snapshot.crash_reports = view;
    }

    pub(crate) fn set_aliases(&self, view: crate::window::AliasView) {
        self.lock().snapshot.aliases = view;
    }

    pub(crate) fn set_ip_protection(&self, view: crate::app::ip_protection::View) {
        self.lock().snapshot.ip_protection = view;
    }
    /// Changes a setting as a form of the Settings page sends it, with these fields: for Settings
    /// drawn in GPUI. The window applies it as it applies the page's (`take_update`).
    pub(crate) fn change(&self, key: &str, fields: &[(&str, &str)]) -> bool {
        let mut form = url::form_urlencoded::Serializer::new(String::new());
        for (name, value) in fields {
            form.append_pair(name, value);
        }
        let form = form.finish();
        let mut state = self.lock();
        state.snapshot.status = None;
        state.mutate(key, &form)
    }

    /// Reads the settings as the pages draw them: Settings drawn in GPUI draws from the same
    /// snapshot.
    pub(crate) fn with_snapshot<R>(&self, read: impl FnOnce(&PageSnapshot) -> R) -> R {
        read(&self.lock().snapshot)
    }

    pub(crate) fn take_update(&self) -> Option<PageUpdate> {
        let mut state = self.lock();
        if !std::mem::take(&mut state.pending) {
            return None;
        }
        let open_profiles = std::mem::take(&mut state.open_profiles);
        let operations = std::mem::take(&mut state.operations);
        let snap = &state.snapshot;
        Some(PageUpdate {
            theme: snap.theme,
            agent_panel_left: snap.agent_panel_left,
            show_download_button: snap.show_download_button,
            show_home_button: snap.show_home_button,
            accent: snap.accent,
            open_profiles,
            search_engine: snap.search_engine,
            restore_session: snap.restore_session,
            site: snap.site.clone(),
            preferences: snap.preferences.clone(),
            operations,
            bookmark_bar: snap.bookmark_bar,
            show_full_urls: snap.show_full_urls,
            horizontal_tabs: snap.horizontal_tabs,
            hide_tabs: snap.hide_tabs,
            start_color: snap.start_color,
            start_clock: snap.start_clock,
            start_greeting: snap.start_greeting,
            start_shortcuts: snap.start_shortcuts,
            agent_open: snap.agent_open,
        })
    }

    pub(crate) fn set_vault(&self, vault: Option<Arc<str>>) {
        self.lock().snapshot.vault = vault;
    }

    /// The folder of the window's profile, whose diary and Memory Vault the pages read.
    pub(crate) fn set_folder(&self, folder: Option<std::path::PathBuf>) {
        self.lock().snapshot.folder = folder;
    }

    /// Whether the Diary page was asked for since this was last called.
    pub(crate) fn take_diary_opened(&self) -> bool {
        std::mem::take(&mut self.lock().diary_opened)
    }

    /// Whether Connected Apps was asked for since this was last called.
    pub(crate) fn take_connect_opened(&self) -> bool {
        std::mem::take(&mut self.lock().connect_opened)
    }

    /// What the last check of the person's sign-ins found.
    pub(crate) fn set_connect_found(&self, found: sid_harness::connect::Found) {
        self.lock().snapshot.connect_found = Some(Arc::new(found));
    }

    /// What the Memory Vault pages have asked since this was last called.
    pub(crate) fn take_vault_requests(&self) -> Vec<crate::vault::Asked> {
        std::mem::take(&mut self.lock().vault_requests)
    }

    pub(crate) fn take_download_drag(&self) -> Option<u32> {
        let (id, when) = self.lock().download_drag.take()?;
        (when.elapsed() < std::time::Duration::from_millis(400)).then_some(id)
    }

    pub(crate) fn status(&self, message: impl Into<String>, error: bool) {
        // The line of Settings says it in the language of Sid's screens when it is a sentence of
        // Sid's; what the system said (an error) stays as it came.
        self.lock().snapshot.status = Some((crate::locale::message(message.into()), error));
    }

    pub(crate) fn set_default_browser(&self, status: Option<bool>) {
        self.lock().snapshot.default_browser = status;
    }

    pub(crate) fn update_private_rows(&self, rows: Vec<crate::private_data::Summary>) {
        self.lock().snapshot.private_rows = rows;
    }

    /// A render of the window: whether it takes the snapshot now. Within
    /// `RENDER_SNAPSHOT_EVERY` of the last one it is put off, for the window's tick to take
    /// (`snapshot_put_off`).
    pub(crate) fn render_takes_snapshot(&self) -> bool {
        let mut state = self.lock();
        if state
            .published_at
            .is_some_and(|at| at.elapsed() < RENDER_SNAPSHOT_EVERY)
        {
            state.publish_put_off = true;
            return false;
        }
        true
    }

    /// Whether a render put off the snapshot and it is due now.
    pub(crate) fn snapshot_put_off(&self) -> bool {
        let state = self.lock();
        state.publish_put_off
            && state
                .published_at
                .is_none_or(|at| at.elapsed() >= RENDER_SNAPSHOT_EVERY)
    }
}
