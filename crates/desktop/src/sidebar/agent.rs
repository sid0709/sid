mod browser;
mod chat;
mod conduct;
mod decisions;
mod input;
mod options;
mod pictures;
mod search;
mod talk;
#[cfg(test)]
mod tests;
mod tools;

pub(crate) use chat::Chat;
pub(crate) use pictures::Picture;
pub(crate) use talk::Picked;

/// A question about something picked on a page, answered with no page opened.
pub(crate) fn ask_picked(
    hub: &AgentHub,
    chat: &Chat,
    picked: &Picked,
    prompt: &str,
    language: &str,
) -> Result<String, String> {
    conduct::ask_picked(hub, chat, picked, prompt, language)
}

use std::{
    collections::HashSet,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SendError, Sender, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use browser_core::{
    BrowserPreferences, DiaryEntry, EngineEvent, NEW_TAB, NavigationCommand, TabId, Tabs,
};
use engine_cef::{Engine, PageReply, PageRequest};
use serde_json::{Value, json};
use sid_harness::{
    action::Action,
    lookup::Draft,
    observe::Observation,
    ports::{Browser, ToolPort},
    run::{Agent, Question, Status, Step},
};

use browser::TabBrowser;
use conduct::{DraftPage, Journey};

use crate::agent_settings::AgentHub;

/// How long a page the closing actions went to is given to draw before the screen is looked at.
const CLOSING_SETTLE: Duration = Duration::from_millis(700);

pub(crate) enum Command {
    Message(String),
    Answer {
        id: String,
        text: String,
        allow: Option<bool>,
    },
    Continue,
}

pub(crate) enum Event {
    Page(PageRequest, Sender<PageReply>),
    Navigate(NavigationCommand, Sender<PageReply>),
    CursorWorld(i64),
    Progress(String),
    Resources(Vec<sid_harness::resource::ResourceEvent>),
    Plan(sid_harness::milestones::Milestones),
    Action(String),
    Question(Question),
    Paused(String),
    Finished(Result<String, String>),
    Picture(pictures::Picture),
    /// A line of what the run is doing, such as what it understood of the request.
    Note(Note),
    /// The answer a web search drafted, while it is checked on its page.
    Draft(DraftNote),
    TabChanged,
    Observed,
}

pub(crate) struct Note {
    pub text: String,
    pub detail: String,
}

pub(crate) enum DraftNote {
    /// The answer as the search is still writing it.
    Writing(String),
    /// What was shown as it was written is taken back.
    Withdrawn,
    /// The answer the search found, being checked on its page.
    Checking {
        answer: String,
        url: String,
        title: String,
    },
    /// The browser run ended; `checked` when the page confirmed the draft.
    Settled { checked: bool },
}

pub(crate) struct Run {
    pub tab: TabId,
    started: Instant,
    cursor_world: Option<i64>,
    pressed_mouse: Option<Value>,
    last_input: Option<Instant>,
    load_failure: Option<String>,
    navigating: bool,
    pub events: Receiver<Event>,
    commands: Sender<Command>,
    cancelled: Arc<AtomicBool>,
}

impl Run {
    pub(crate) fn start(
        tab: TabId,
        goal: String,
        chat: Chat,
        hub: &AgentHub,
        profile: &browser_core::Profile,
        store: Option<crate::private_data::Store>,
    ) -> Result<Self, String> {
        let hub = hub.clone();
        let preferences = profile.preferences.clone();
        let diary = profile.diary.clone();
        let (events, events_rx) = mpsc::channel();
        let (commands, commands_rx) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        let window = conduct::Window {
            events,
            commands: commands_rx,
            cancelled: cancelled.clone(),
        };
        thread::Builder::new()
            .name("sid-agent".into())
            .spawn(move || {
                let result = job(&hub, goal, chat, &preferences, &diary, store)
                    .and_then(|job| conduct::conduct(job, &window));
                let _ = window.events.send(Event::Finished(result));
            })
            .map_err(|err| format!("Could not start the agent: {err}"))?;
        Ok(Self {
            tab,
            started: Instant::now(),
            cursor_world: None,
            pressed_mouse: None,
            last_input: None,
            load_failure: None,
            navigating: false,
            events: events_rx,
            commands,
            cancelled,
        })
    }

    pub(crate) fn elapsed(&self) -> u64 {
        self.started.elapsed().as_secs()
    }

    pub(crate) fn send(&self, command: Command) -> Result<(), SendError<Command>> {
        self.commands.send(command)
    }

    pub(crate) fn follows_popup(&self, source: TabId) -> bool {
        source == self.tab
            && self
                .last_input
                .is_some_and(|at| at.elapsed().as_millis() < 650)
    }

    pub(crate) fn cleanup(mut self, engine: &mut Engine) {
        self.cancelled.store(true, Ordering::Release);
        if let Some(mut mouse) = self.pressed_mouse.take() {
            mouse["type"] = json!("mouseReleased");
            mouse["buttons"] = json!(0);
            engine.agent_request(self.tab, PageRequest::Mouse(mouse), mpsc::channel().0);
        }
        if let Some(world) = self.cursor_world {
            engine.agent_request(
                self.tab,
                PageRequest::Cursor(world, None),
                mpsc::channel().0,
            );
        }
    }

    pub(crate) fn report_load_failure(&mut self, tab: TabId, reason: &str) {
        if self.tab == tab {
            self.load_failure = Some(reason.to_owned());
        }
    }

    pub(crate) fn dispatch(
        &mut self,
        event: Event,
        engine: &mut Engine,
        tabs: &mut Tabs,
        visible: bool,
    ) -> Option<Event> {
        match event {
            Event::Page(PageRequest::Frame, reply) => {
                if let Some(reason) = self.load_failure.take() {
                    let _ = reply.send(Ok(json!({ "loadFailure": reason })));
                } else if !self.navigating
                    && tabs.active().is_some_and(|tab| tab.address == NEW_TAB)
                {
                    let _ = reply.send(Ok(json!({ "startPage": true })));
                } else {
                    engine.agent_request(self.tab, PageRequest::Frame, reply);
                }
            }
            Event::Observed => self.navigating = false,
            Event::Page(PageRequest::Screenshot, reply) if !visible => {
                let _ = reply.send(Err("The page is running in the background.".into()));
            }
            Event::Page(PageRequest::Cursor(_, Some(_)), reply) if !visible => {
                let _ = reply.send(Ok(json!({})));
            }
            Event::Page(request, reply) => {
                if matches!(request, PageRequest::Mouse(_) | PageRequest::Key(_)) {
                    self.last_input = Some(Instant::now());
                }
                if let PageRequest::Mouse(mouse) = &request {
                    match mouse["type"].as_str() {
                        Some("mousePressed") => self.pressed_mouse = Some(mouse.clone()),
                        Some("mouseReleased") => self.pressed_mouse = None,
                        _ => {}
                    }
                }
                engine.agent_request(self.tab, request, reply);
            }
            Event::Navigate(command, reply) => {
                if matches!(command, NavigationCommand::Back)
                    && tabs.active().is_none_or(|tab| !tab.navigation.can_go_back)
                {
                    let _ = reply.send(Err("The tab has no page to go back to.".into()));
                    return None;
                }
                self.load_failure = None;
                self.navigating = matches!(command, NavigationCommand::Load(_));
                if engine.command(self.tab, command.clone()) {
                    let _ = reply.send(Ok(json!({})));
                } else if let NavigationCommand::Load(url) = command {
                    tabs.apply(EngineEvent::Address(self.tab, url));
                    tabs.apply(EngineEvent::Title(self.tab, String::new()));
                    let _ = reply.send(Ok(json!({})));
                    return Some(Event::TabChanged);
                } else {
                    let _ = reply.send(Err("The tab has no page to go back to.".into()));
                }
            }
            Event::CursorWorld(world) => self.cursor_world = Some(world),
            Event::Paused(_) => {
                self.last_input = None;
                return Some(event);
            }
            event => return Some(event),
        }
        None
    }
}

impl Drop for Run {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}

/// What a run is begun with: the key, the person's choices and what their profile lets Sid use.
fn job(
    hub: &AgentHub,
    goal: String,
    chat: Chat,
    preferences: &BrowserPreferences,
    diary: &[DiaryEntry],
    store: Option<crate::private_data::Store>,
) -> Result<conduct::Job, String> {
    let options = options::RunOptions::new(
        hub.provider()?,
        hub.settings(),
        preferences,
        diary,
        store.as_ref(),
    )?;
    // A window that keeps nothing keeps no yes either.
    let grants = store.is_some().then(|| hub.root().join("grants.json"));
    let (tools, catalog) = tools::Tools::catalog(store)?;
    Ok(conduct::Job {
        goal,
        chat,
        options,
        tools,
        catalog,
        runs: hub.runs_folder(),
        grants,
    })
}

/// The questions the run waits on an answer to.
#[derive(Default)]
struct Asked {
    /// Those whose answers decide whether something is done.
    permissions: HashSet<String>,
    /// The one that waits to let a tool run.
    tool: Option<String>,
}

fn run(
    agent: &Agent,
    id: &str,
    browser: &mut TabBrowser,
    commands: &Receiver<Command>,
    tools: &dyn ToolPort,
    journey: &mut Journey,
) -> Result<String, String> {
    let mut results = Vec::new();
    let mut survey = false;
    let mut focus = Vec::new();
    let mut asked = Asked::default();
    let mut plan = None;
    loop {
        browser.check()?;
        while let Ok(command) = commands.try_recv() {
            apply(agent, id, command, &mut asked, tools, browser, journey)?;
        }
        browser.survey_focus.clone_from(&focus);
        let mut observation = match browser.observe(survey) {
            Ok(observation) => observation,
            Err(error) => {
                browser.check()?;
                browser.hide_cursor();
                journey.waiting = Some(error.message.clone());
                browser.event(Event::Paused(error.message));
                let command = commands.recv().map_err(|_| "Stopped.".to_owned())?;
                journey.waiting = None;
                apply(agent, id, command, &mut asked, tools, browser, journey)?;
                continue;
            }
        };
        observation.results = std::mem::take(&mut results);
        journey.page = (observation.url.clone(), observation.title.clone());
        // A draft from the web search ends the run when the page holds it, with no call to the
        // driving model.
        let checked = match journey.draft_for_look() {
            (Some(draft), first) => {
                check_draft(agent, id, browser, &mut observation, &draft, first, journey)?
            }
            (None, _) => None,
        };
        let mut step = match checked {
            Some(step) => {
                journey.checked_draft = true;
                step
            }
            None => agent
                .step(id, observation)
                .map_err(|error| error.to_string())?,
        };
        browser.check()?;
        if !step.resource_events.is_empty() {
            browser.event(Event::Resources(std::mem::take(&mut step.resource_events)));
        }
        if let Some(milestones) = step.milestones.take()
            && plan.as_ref() != Some(&milestones)
        {
            plan = Some(milestones.clone());
            browser.event(Event::Plan(milestones));
        }
        if step.status == Status::Working && !step.message.trim().is_empty() {
            browser.event(Event::Progress(step.message.clone()));
        }
        for question in step.questions.iter().filter(|q| q.answer.is_none()) {
            if question.tool {
                asked.tool = Some(question.id.clone());
            }
            if question.needs_decision() {
                asked.permissions.insert(question.id.clone());
            }
            browser.event(Event::Question(question.clone()));
        }
        match step.status {
            Status::Done | Status::Stuck => {
                close(agent, id, browser, &step.actions, journey);
                let message = closing_message(&step);
                let done = step.status == Status::Done;
                journey.last = Some(step);
                return if done { Ok(message) } else { Err(message) };
            }
            Status::Working | Status::NeedPerson => {}
        }
        if step.status == Status::Working && !step.waiting_for_tool {
            // An instruction arriving during a model call takes priority over its pending batch.
            match commands.try_recv() {
                Ok(command) => {
                    apply(agent, id, command, &mut asked, tools, browser, journey)?;
                    continue;
                }
                Err(TryRecvError::Disconnected) => return Err("Stopped.".into()),
                Err(TryRecvError::Empty) => {}
            }
            results = browser.act(&step.actions).map_err(|error| error.message)?;
        }
        if step.status == Status::NeedPerson
            || step.waiting_for_tool
            || step.hand.is_some()
            || step.awaiting.is_some()
            || (!asked.permissions.is_empty() && step.actions.is_empty())
        {
            browser.hide_cursor();
            let message = step
                .hand
                .as_ref()
                .or(step.stop.as_ref())
                .map(|stop| {
                    [stop.problem.as_str(), &stop.action]
                        .join(" ")
                        .trim()
                        .to_owned()
                })
                .filter(|text| !text.is_empty())
                .unwrap_or_else(|| step.message.clone());
            journey.waiting = Some(message.clone());
            browser.event(Event::Paused(message));
            let command = commands.recv().map_err(|_| "Stopped.".to_owned())?;
            journey.waiting = None;
            if step.status == Status::NeedPerson {
                agent.resume(id).map_err(|error| error.to_string())?;
            }
            apply(agent, id, command, &mut asked, tools, browser, journey)?;
        } else if step.actions.is_empty() {
            browser.wait(Duration::from_millis(180))?;
        }
        survey = step.survey;
        focus = step.survey_focus;
    }
}

/// Checks the search's draft on the page looked at. On the first look a draft the page does not
/// hold gets a second chance: on the page it came from, when the run may go there, or on this page
/// looked at again.
fn check_draft(
    agent: &Agent,
    id: &str,
    browser: &mut TabBrowser,
    observation: &mut Observation,
    draft: &Draft,
    first: bool,
    journey: &mut Journey,
) -> Result<Option<Step>, String> {
    let failed = |error| format!("The draft could not be checked: {error}");
    let ended = agent
        .check_draft(id, observation, draft, !first)
        .map_err(failed)?;
    if ended.is_some() || !first {
        return Ok(ended);
    }
    let results = std::mem::take(&mut observation.results);
    match journey.may_open(&observation.url, &draft.url) {
        DraftPage::Shown => {
            *observation = browser.observe(false).map_err(|error| error.message)?;
        }
        DraftPage::Open => {
            browser
                .open(&draft.url)
                .map_err(|error| format!("The page of the draft could not be opened: {error}"))?;
            *observation = browser.observe(false).map_err(|error| error.message)?;
        }
        DraftPage::Elsewhere => {}
    }
    observation.results = results;
    journey.page = (observation.url.clone(), observation.title.clone());
    agent
        .check_draft(id, observation, draft, true)
        .map_err(failed)
}

/// Does what a finished run still does on the page, such as a scroll to the line the answer was
/// read from, then looks once at the screen that leaves, which the run's folder keeps.
fn close(
    agent: &Agent,
    id: &str,
    browser: &mut TabBrowser,
    actions: &[Action],
    journey: &mut Journey,
) {
    for action in actions {
        if browser.act(std::slice::from_ref(action)).is_err() {
            return;
        }
    }
    if browser.wait(CLOSING_SETTLE).is_ok()
        && let Ok(look) = browser.observe(false)
    {
        agent.record_closing(id, &look.screenshot, &look.url, &look.title);
        journey.page = (look.url, look.title);
    }
    browser.hide_cursor();
}

/// What the person is told as the run ends.
fn closing_message(step: &Step) -> String {
    step.answer
        .clone()
        .filter(|answer| !answer.trim().is_empty())
        .or_else(|| {
            step.stop.as_ref().map(|stop| {
                [stop.problem.as_str(), &stop.action]
                    .join(" ")
                    .trim()
                    .to_owned()
            })
        })
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| {
            if !step.message.trim().is_empty() {
                step.message.clone()
            } else if step.status == Status::Done {
                "Done.".into()
            } else {
                "Sid could not continue.".into()
            }
        })
}

fn apply(
    agent: &Agent,
    id: &str,
    command: Command,
    asked: &mut Asked,
    tools: &dyn ToolPort,
    browser: &TabBrowser,
    journey: &Journey,
) -> Result<(), String> {
    match command {
        Command::Message(text) => {
            journey.said(&text);
            agent.say(id, &text)
        }
        Command::Answer {
            id: question,
            text,
            allow,
        } => {
            if let Some(allow) = allow {
                asked.permissions.remove(&question);
                if asked.tool.as_deref() == Some(&question) {
                    asked.tool = None;
                    browser.check()?;
                    return agent
                        .resolve_tool(id, &question, allow, tools, |event| {
                            browser.event(Event::Resources(vec![event.clone()]));
                        })
                        .map_err(|error| error.to_string());
                }
            }
            let heard = agent.answer_decided(id, &question, &text, allow);
            if heard.is_ok() {
                for line in journey.keep_grants(agent, id) {
                    browser.event(Event::Note(Note {
                        text: line,
                        detail: String::new(),
                    }));
                }
            }
            heard
        }
        Command::Continue => agent.say(
            id,
            "I’m ready for you to continue. Check the page as it is now.",
        ),
    }
    .map_err(|error| error.to_string())
}
