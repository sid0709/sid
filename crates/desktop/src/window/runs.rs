//! Browser runs started from the Runs panel. Each owns one tab and uses the same
//! browser-action approval gate as a scheduled task.

mod panel;

use std::{
    collections::{HashSet, VecDeque},
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, TryRecvError},
    },
    time::Instant,
};

use browser_core::{NEW_TAB, NavigationCommand, TabId, address_allowed};
use engine_cef::{Engine, Viewport};
use gpui::{AppContext as _, Context, Entity, Window};
use raw_window_handle::HasWindowHandle;

use super::BrowserWindow;
use crate::{
    address_bar::AddressBar,
    agent_settings::AgentHub,
    locale::t,
    sidebar::agent::{Command, Event, Request, Run, Started},
};

const MAX_ACTIVE: usize = 3;
const MAX_FINISHED: usize = 30;
const MAX_PROMPT_CHARS: usize = 4_000;
const RESULT_LIMIT: usize = 64 * 1024;
const RESULT_FILE: &str = "background-result.json";

pub(super) struct RunManager {
    pub(super) scheduled: Vec<super::scheduled::Hosted>,
    input: Entity<AddressBar>,
    active: Vec<BackgroundRun>,
    finished: VecDeque<FinishedRun>,
    error: Option<String>,
    last_elapsed_refresh: Instant,
}

struct BackgroundRun {
    title: String,
    sites: Vec<String>,
    run: Run,
    asks: Receiver<Request>,
    trace: String,
    directory: PathBuf,
    paused: Arc<AtomicBool>,
    deferred: Option<Event>,
    approval: Option<Approval>,
    next_approval: u64,
    questions: HashSet<String>,
    step: String,
    failure: Option<String>,
}

enum Decision {
    Browser(Sender<bool>),
    Question(String),
}

struct Approval {
    id: u64,
    text: String,
    address: String,
    decision: Decision,
}

#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) enum Ending {
    Done(String),
    Failed(String),
    Cancelled,
}

impl Ending {
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Done(_) => "Done",
            Self::Failed(_) => "Failed",
            Self::Cancelled => "Cancelled",
        }
    }

    pub(crate) fn summary(&self) -> &str {
        match self {
            Self::Done(text) | Self::Failed(text) => text,
            Self::Cancelled => "",
        }
    }

    fn limit(&mut self) {
        if let Self::Done(text) | Self::Failed(text) = self {
            // Escaped JSON may need several bytes for a single input byte.
            text.truncate(text.floor_char_boundary(RESULT_LIMIT / 8));
        }
    }
}

#[derive(serde::Deserialize, serde::Serialize)]
pub(crate) struct SavedResult {
    pub(crate) ending: Ending,
    pub(crate) elapsed: u64,
}

impl SavedResult {
    fn write(&self, directory: &Path) -> io::Result<()> {
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        serde_json::to_writer(file.as_file_mut(), self)?;
        file.as_file_mut().flush()?;
        file.persist(directory.join(RESULT_FILE))?;
        Ok(())
    }

    pub(crate) fn read(directory: &Path) -> Option<Self> {
        let file = fs::File::open(directory.join(RESULT_FILE)).ok()?;
        serde_json::from_reader(file.take(RESULT_LIMIT as u64)).ok()
    }
}

struct FinishedRun {
    tab: TabId,
    title: String,
    trace: String,
    result: SavedResult,
}

impl RunManager {
    pub(super) fn new(cx: &mut Context<BrowserWindow>) -> Self {
        Self {
            scheduled: Vec::new(),
            input: cx.new(|cx| {
                AddressBar::with_placeholder(cx, "", t("Describe a background task")).multiline(5)
            }),
            active: Vec::new(),
            finished: VecDeque::new(),
            error: None,
            last_elapsed_refresh: Instant::now(),
        }
    }

    pub(super) fn has_background(&self) -> bool {
        !self.scheduled.is_empty() || !self.active.is_empty()
    }

    pub(super) fn owns(&self, tab: TabId) -> bool {
        self.active.iter().any(|task| task.run.tab == tab)
            || self.scheduled.iter().any(|task| task.tab == tab)
    }

    pub(super) fn load_failed(&mut self, tab: TabId, reason: &str) {
        if let Some(task) = self.find(tab) {
            task.run.report_load_failure(tab, reason);
        } else if let Some(task) = self.scheduled.iter_mut().find(|task| task.tab == tab) {
            task.run.report_load_failure(tab, reason);
        }
    }

    fn find(&mut self, tab: TabId) -> Option<&mut BackgroundRun> {
        self.active.iter_mut().find(|task| task.run.tab == tab)
    }

    fn finish(
        &mut self,
        at: usize,
        mut ending: Ending,
        engine: &mut Engine,
        tabs: &mut browser_core::Tabs,
    ) {
        let task = self.active.remove(at);
        let tab = task.run.tab;
        let elapsed = task.run.elapsed();
        task.run.cleanup(engine, tabs);
        engine.release_background(tab);
        ending.limit();
        let result = SavedResult { ending, elapsed };
        if let Err(error) = result.write(&task.directory) {
            eprintln!("Sid: could not save the background run result: {error}");
        }
        self.finished.push_front(FinishedRun {
            tab,
            title: task.title,
            trace: task.trace,
            result,
        });
        self.finished.truncate(MAX_FINISHED);
    }

    pub(super) fn stop(&mut self, engine: &mut Engine, tabs: &mut browser_core::Tabs) {
        while !self.active.is_empty() {
            self.finish(self.active.len() - 1, Ending::Cancelled, engine, tabs);
        }
    }
}

fn in_use(background: usize, scheduled: usize, foreground: bool) -> usize {
    background + scheduled + usize::from(foreground)
}

impl BrowserWindow {
    pub(crate) fn run_slot_available(&self) -> bool {
        self.run_slots_in_use() < MAX_ACTIVE
    }

    pub(crate) fn background_run_owns(&self, tab: TabId) -> bool {
        self.runs.owns(tab)
    }

    pub(super) fn foreground_run_owns(&self, tab: TabId) -> bool {
        self.sidebar.owns_tab(tab) || self.full_run.as_ref().is_some_and(|run| run.owns(tab))
    }

    fn run_slots_in_use(&self) -> usize {
        in_use(
            self.runs.active.len(),
            self.runs.scheduled.len(),
            self.sidebar.has_run() || self.full_run.is_some(),
        )
    }

    fn start_parallel_run(&mut self, cx: &mut Context<Self>) {
        let prompt = self.runs.input.read(cx).text().trim().to_owned();
        if prompt.is_empty() || !self.uses_ai() || self.full_agent || self.closing {
            return;
        }
        if !self.run_slot_available() {
            self.runs.error = Some(t("All background run slots are in use.").into());
            cx.notify();
            return;
        }
        let Some((front, address, host, container)) = self.tabs.active().and_then(|tab| {
            let address = url::Url::parse(&tab.address).ok()?;
            if !address.username().is_empty() || address.password().is_some() {
                return None;
            }
            Some((
                tab.id,
                tab.address.clone(),
                browser_core::web_host(&tab.address)?,
                tab.container.clone(),
            ))
        }) else {
            self.runs.error = Some(t("Open a website to start a background run.").into());
            cx.notify();
            return;
        };
        let prompt: String = prompt.chars().take(MAX_PROMPT_CHARS).collect();
        let tab = self.tabs.keep_selection(|tabs| {
            let tab = tabs.open_after(front, NEW_TAB.into());
            tabs.activate(front);
            tab
        });
        if container.is_some() && self.tabs.set_container(tab, container.clone()) {
            self.engine.set_container(tab, container.as_deref());
        }
        let hub = cx.global::<AgentHub>();
        match Run::start_parallel(tab, &prompt, address, hub, &self.profile.preferences) {
            Ok(Started {
                run,
                asks,
                folder,
                paused,
            }) => {
                self.runs.active.push(BackgroundRun {
                    title: prompt
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .chars()
                        .take(120)
                        .collect(),
                    sites: vec![host],
                    run,
                    asks,
                    directory: hub.runs_folder().join(&folder),
                    trace: folder,
                    paused,
                    deferred: None,
                    approval: None,
                    next_approval: 0,
                    questions: HashSet::new(),
                    step: t("Preparing the task").into(),
                    failure: None,
                });
                self.runs
                    .input
                    .update(cx, |input, cx| input.set_text("", cx));
                self.runs.error = None;
            }
            Err(error) => {
                self.tabs.close(tab);
                self.engine.close(tab);
                self.runs.error = Some(error);
            }
        }
        cx.notify();
    }

    pub(super) fn park_parallel_runs(&mut self, window: &Window, shown: &[Option<TabId>]) {
        if self.runs.active.is_empty() {
            return;
        }
        let Ok(parent) = HasWindowHandle::window_handle(window) else {
            return;
        };
        let viewport = self.viewport.bounds().unwrap_or_else(|| {
            let size = window.viewport_size();
            Viewport {
                x: 0,
                y: 0,
                width: (size.width.to_f64() as i32).max(1),
                height: (size.height.to_f64() as i32).max(1),
                scale: window.scale_factor(),
            }
        });
        for task in &mut self.runs.active {
            let id = task.run.tab;
            if shown.contains(&Some(id)) {
                continue;
            }
            if let Some(tab) = self.tabs.iter().find(|tab| tab.id == id)
                && (tab.address != NEW_TAB || self.engine.has_page(id))
                && let Err(error) =
                    self.engine
                        .prepare_background(id, &tab.address, parent, viewport)
            {
                task.failure = Some(error.to_string());
            }
        }
    }

    pub(super) fn poll_parallel_runs(&mut self, cx: &mut Context<Self>) {
        if !self.runs.has_background() {
            return;
        }
        if self.closing || !self.uses_ai() {
            self.runs.stop(&mut self.engine, &mut self.tabs);
            cx.notify();
            return;
        }
        let mut changed = false;
        for at in (0..self.runs.active.len()).rev() {
            let task = &mut self.runs.active[at];
            let (ending, update) = task.poll(&mut self.engine, &mut self.tabs);
            changed |= update;
            if let Some(ending) = ending {
                self.runs
                    .finish(at, ending, &mut self.engine, &mut self.tabs);
                changed = true;
            }
        }
        if self.runs.last_elapsed_refresh.elapsed().as_secs() >= 1 {
            self.runs.last_elapsed_refresh = Instant::now();
            changed |= self.sidebar.is_runs_open();
        }
        if changed {
            cx.notify();
        }
    }

    pub(super) fn parallel_popup(
        &mut self,
        tab: TabId,
        popup: Option<TabId>,
        address: &str,
    ) -> bool {
        let Some(task) = self.runs.find(tab) else {
            return false;
        };
        if let Some(popup) = popup {
            self.engine.refuse_popup(popup);
        }
        if task.approval.is_none()
            && !task.paused.load(Ordering::Acquire)
            && task.run.follows_popup(tab)
            && address_allowed(&task.sites, address)
        {
            self.engine
                .command(tab, NavigationCommand::Load(address.to_owned()));
        }
        true
    }

    fn cancel_parallel_run(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if let Some(at) = self.runs.active.iter().position(|task| task.run.tab == tab) {
            self.runs
                .finish(at, Ending::Cancelled, &mut self.engine, &mut self.tabs);
            cx.notify();
        }
    }

    fn toggle_parallel_pause(&mut self, tab: TabId, cx: &mut Context<Self>) {
        if let Some(task) = self.runs.find(tab) {
            task.paused.fetch_xor(true, Ordering::AcqRel);
            cx.notify();
        }
    }

    fn answer_parallel_run(&mut self, tab: TabId, id: u64, allow: bool, cx: &mut Context<Self>) {
        let address = self
            .tabs
            .iter()
            .find(|item| item.id == tab && !item.navigation.loading)
            .map(|item| item.address.clone());
        let Some(task) = self.runs.find(tab) else {
            return;
        };
        if task.paused.load(Ordering::Acquire) {
            return;
        }
        if let Some(question) = take_approval(&mut task.approval, id) {
            let allow =
                allow && approval_is_current(address.as_deref(), &question.address, &task.sites);
            match question.decision {
                Decision::Browser(reply) => {
                    let _ = reply.send(allow);
                }
                Decision::Question(id) => {
                    let _ = task.run.send(Command::Answer {
                        id,
                        text: if allow { "Yes" } else { "No" }.into(),
                        allow: Some(allow),
                    });
                }
            }
            cx.notify();
        }
    }
}

fn take_approval(pending: &mut Option<Approval>, id: u64) -> Option<Approval> {
    pending.take_if(|approval| approval.id == id)
}

pub(super) fn approval_is_current(
    address: Option<&str>,
    approved_address: &str,
    sites: &[String],
) -> bool {
    address == Some(approved_address) && address_allowed(sites, approved_address)
}

/// While paused, holds a browser request with its reply channel so it can be dispatched
/// exactly once after the run resumes.
pub(super) fn next_background_event(
    events: &Receiver<Event>,
    deferred: &mut Option<Event>,
    paused: bool,
) -> Result<Option<Event>, TryRecvError> {
    if paused && deferred.is_some() {
        return Ok(None);
    }
    let event = if let Some(event) = deferred.take() {
        event
    } else {
        match events.try_recv() {
            Ok(event) => event,
            Err(TryRecvError::Empty) => return Ok(None),
            Err(error) => return Err(error),
        }
    };
    if paused && matches!(event, Event::Page(_, _) | Event::Navigate(_, _)) {
        *deferred = Some(event);
        return Ok(None);
    }
    Ok(Some(event))
}

impl BackgroundRun {
    fn poll(
        &mut self,
        engine: &mut Engine,
        tabs: &mut browser_core::Tabs,
    ) -> (Option<Ending>, bool) {
        if let Some(reason) = self.failure.take() {
            return (Some(Ending::Failed(reason)), true);
        }
        let Some(tab) = tabs.iter().find(|tab| tab.id == self.run.tab) else {
            return (Some(Ending::Cancelled), true);
        };
        let address = tab.address.clone();
        if tab.renderer_exit.is_some() {
            return (
                Some(Ending::Failed(
                    t("The run’s page stopped responding.").into(),
                )),
                true,
            );
        }
        if address != NEW_TAB && !address_allowed(&self.sites, &address) {
            return (
                Some(Ending::Failed(t("The tab left the run’s site.").into())),
                true,
            );
        }
        self.run.note_visit(tab.id, &address);
        let mut changed = self.receive_approval();
        let paused = self.paused.load(Ordering::Acquire);
        for _ in 0..32 {
            let event = match next_background_event(&self.run.events, &mut self.deferred, paused) {
                Ok(Some(event)) => event,
                Ok(None) => break,
                Err(_) => {
                    return (
                        Some(Ending::Failed(
                            t("Sid’s connection to the task closed.").into(),
                        )),
                        true,
                    );
                }
            };
            // A browser action that could leave the chosen site is refused before navigation.
            if let Event::Navigate(NavigationCommand::Load(destination), reply) = &event
                && !address_allowed(&self.sites, destination)
            {
                let _ = reply.send(Err(t("The tab left the run’s site.").into()));
                continue;
            }
            let Some(event) = self.run.dispatch(event, engine, tabs, false) else {
                continue;
            };
            changed = true;
            match event {
                Event::Progress(step) | Event::Action(step) => self.step = step,
                Event::Note(note) => self.step = note.text,
                Event::Question(question) => {
                    if !self.questions.insert(question.id.clone()) {
                        continue;
                    }
                    if question.needs_decision() && !question.tool && self.approval.is_none() {
                        self.ask(
                            question.text,
                            address.clone(),
                            Decision::Question(question.id),
                        );
                    } else {
                        let _ = self.run.send(Command::Skip(question.id));
                    }
                }
                Event::Paused(text) | Event::Awaiting(text) => {
                    if self.approval.is_none() {
                        return (Some(Ending::Failed(text)), true);
                    }
                    self.step = text;
                }
                Event::Finished(result) => {
                    let ending = match result {
                        Ok(answer) => Ending::Done(answer),
                        Err(error) if error == "Stopped." => Ending::Cancelled,
                        Err(error) => Ending::Failed(error),
                    };
                    return (Some(ending), true);
                }
                _ => {}
            }
        }
        (None, changed)
    }

    fn receive_approval(&mut self) -> bool {
        if self.approval.is_some() {
            return false;
        }
        let Ok(request) = self.asks.try_recv() else {
            return false;
        };
        self.ask(
            format!("{} · {}", t(request.ask.words()), request.detail),
            request.page,
            Decision::Browser(request.reply),
        );
        true
    }

    fn ask(&mut self, text: String, address: String, decision: Decision) {
        self.next_approval += 1;
        self.approval = Some(Approval {
            id: self.next_approval,
            text,
            address,
            decision,
        });
    }
}

fn elapsed(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduled_and_foreground_runs_use_the_same_three_slots() {
        assert!(in_use(2, 0, false) < MAX_ACTIVE);
        assert_eq!(in_use(2, 1, false), MAX_ACTIVE);
        assert_eq!(in_use(0, 3, false), MAX_ACTIVE);
        assert_eq!(in_use(1, 1, true), MAX_ACTIVE);
    }

    #[test]
    fn an_approval_never_moves_to_a_different_page() {
        let sites = ["example.org".into()];
        let original = "https://example.org/forms";
        assert!(approval_is_current(Some(original), original, &sites));
        assert!(!approval_is_current(
            Some("https://example.org/confirmation"),
            original,
            &sites
        ));
        assert!(!approval_is_current(None, original, &sites));
        let outside = "https://other.example/forms";
        assert!(!approval_is_current(Some(outside), outside, &sites));
    }

    #[test]
    fn a_delayed_click_cannot_consume_the_next_approval() {
        let mut waiting = Some(Approval {
            id: 2,
            text: String::new(),
            address: "https://example.org/".into(),
            decision: Decision::Question("new-question".into()),
        });
        assert!(take_approval(&mut waiting, 1).is_none());
        assert!(take_approval(&mut waiting, 2).is_some());
        assert!(take_approval(&mut waiting, 2).is_none());
    }

    #[test]
    fn a_paused_navigation_is_dispatched_only_on_resume() {
        let (sender, events) = std::sync::mpsc::channel();
        let (reply, received) = std::sync::mpsc::channel();
        let address = "https://example.org/";
        sender
            .send(Event::Navigate(
                NavigationCommand::Load(address.into()),
                reply,
            ))
            .unwrap();
        let mut deferred = None;
        assert!(
            next_background_event(&events, &mut deferred, true)
                .unwrap()
                .is_none()
        );
        assert!(
            next_background_event(&events, &mut deferred, true)
                .unwrap()
                .is_none()
        );
        let Some(Event::Navigate(NavigationCommand::Load(url), reply)) =
            next_background_event(&events, &mut deferred, false).unwrap()
        else {
            panic!("resuming dropped the deferred navigation");
        };
        assert_eq!(url, address);
        reply.send(Ok(serde_json::Value::Null)).unwrap();
        assert!(received.recv().unwrap().is_ok());
        assert!(
            next_background_event(&events, &mut deferred, false)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn finished_results_can_be_read_after_the_window_closes() {
        let directory = tempfile::tempdir().unwrap();
        let result = SavedResult {
            ending: Ending::Done("결과".into()),
            elapsed: 18,
        };
        result.write(directory.path()).unwrap();
        let saved = SavedResult::read(directory.path()).unwrap();
        assert_eq!(
            (saved.ending.label(), saved.ending.summary(), saved.elapsed),
            ("Done", "결과", 18)
        );
    }
}
