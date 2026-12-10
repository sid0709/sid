mod browser;
mod chat;
mod conduct;
mod decisions;
mod execution;
pub(crate) mod input;
mod options;
mod pictures;
mod scheduled;
mod search;
mod tabs;
mod talk;
#[cfg(test)]
mod tests;
mod tools;
mod watch;

pub(crate) use browser::Request;
pub(crate) use chat::Chat;
pub(crate) use pictures::Picture;
pub(crate) use scheduled::Started;
pub(crate) use talk::Picked;

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, SendError, Sender},
    },
    thread,
    time::Instant,
};

use browser_core::{BrowserPreferences, EngineEvent, NEW_TAB, NavigationCommand, TabId, Tabs};
use engine_cef::{Engine, PageReply, PageRequest};
use serde_json::{Value, json};
use sid_harness::{action::Kind, learn::Proposal, run::Question};

use crate::{agent_settings::AgentHub, vault::Kit};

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

pub(crate) enum Command {
    Message(String),
    Answer {
        id: String,
        text: String,
        allow: Option<bool>,
    },
    /// The person will not answer a question for a detail of theirs.
    Skip(String),
    /// The answer to a question for a detail, given privately: the vault keeps it as the private
    /// note `key`, named `label`, and only the run's browser is told its words.
    Private {
        id: String,
        key: String,
        label: String,
        value: String,
    },
    Continue,
}

pub(crate) enum Event {
    Page(PageRequest, Sender<PageReply>),
    /// A session script's request, sent by Chromium with the run's tab's storage and no page.
    SessionFetch(engine_cef::SessionRequest, Sender<PageReply>),
    /// The names (never the values) of the cookies the run's tab would send to this address.
    SessionLogin(String, Sender<PageReply>),
    Navigate(NavigationCommand, Sender<PageReply>),
    Tabs(Sender<PageReply>),
    TabAction(Kind, Sender<PageReply>),
    OpenResearch(Vec<String>, Sender<PageReply>),
    ResearchPage(usize, PageRequest, Sender<PageReply>),
    CloseResearch,
    CursorWorld(i64),
    Progress(String),
    /// What the run is held up by, as the header shows it while it lasts; none when the wait is over.
    Status(Option<String>),
    Resources(Vec<sid_harness::resource::ResourceEvent>),
    Plan(sid_harness::milestones::Milestones),
    Action(String),
    Question(Question),
    Paused(String),
    /// The run has nothing else left to do, and waits for the answer to this question.
    Awaiting(String),
    /// The wait for the person is over, and the run goes on.
    Resumed,
    /// Answers the run typed that the vault does not have, which the person may keep.
    Proposals(Vec<Proposal>),
    /// A yes-or-no question about the person that the run stopped on.
    Fact(String),
    Finished(Result<String, String>),
    Picture(pictures::Picture),
    /// A line of what the run is doing, such as what it understood of the request.
    Note(Note),
    /// The answer a web search drafted, while it is checked on its page.
    Draft(DraftNote),
    TabChanged,
    TabPreload(TabId, String),
    ResearchPreload(Vec<(TabId, String)>),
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
    tab_set: Option<tabs::RunTabs>,
    research: Vec<(TabId, String)>,
    started: Instant,
    cursor_world: Option<i64>,
    pressed_mouse: Option<Value>,
    last_input: Option<Instant>,
    load_failure: Option<String>,
    navigating: bool,
    /// The web pages the run's tab went to, oldest first, for the answer's sources.
    visited: Vec<String>,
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
        kit: Receiver<Kit>,
    ) -> Result<Self, String> {
        let hub = hub.clone();
        let preferences = profile.preferences.clone();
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
                // A window with no vault, or one that closed meanwhile, hands out nothing.
                let kit = kit.recv().unwrap_or_default();
                let result = if window.cancelled.load(Ordering::Acquire) {
                    Err("Stopped.".into())
                } else {
                    job(&hub, goal, chat, &preferences, store, kit)
                        .and_then(|job| conduct::conduct(job, &window))
                };
                let _ = window.events.send(Event::Finished(result));
            })
            .map_err(|err| crate::locale::phrase("Could not start the agent: {}", &[&err]))?;
        Ok(Self {
            tab,
            tab_set: Some(tabs::RunTabs::new(tab)),
            research: Vec::new(),
            started: Instant::now(),
            cursor_world: None,
            pressed_mouse: None,
            last_input: None,
            load_failure: None,
            navigating: false,
            visited: Vec::new(),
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

    /// Ends the run's hold on its pages. Tabs the run opened and never typed into are closed; the
    /// original tab, and any tab with input in it, stay open for the person.
    pub(crate) fn cleanup(mut self, engine: &mut Engine, tabs: &mut Tabs) {
        self.cancelled.store(true, Ordering::Release);
        self.close_research(engine);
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
            // The page's file pickers open again for the person.
            engine.agent_request(
                self.tab,
                PageRequest::InterceptFiles(false),
                mpsc::channel().0,
            );
        }
        let Some(mut set) = self.tab_set.take() else {
            return;
        };
        let closing = set.drain_temporary();
        if closing.is_empty() {
            return;
        }
        if tabs.active().is_some_and(|tab| closing.contains(&tab.id)) {
            tabs.activate_any(set.root());
        }
        for id in closing {
            tabs.detach(id);
            engine.close(id);
            if !engine.has_page(id) {
                engine.set_container(id, None);
            }
        }
    }

    pub(crate) fn report_load_failure(&mut self, tab: TabId, reason: &str) {
        if self.tab == tab {
            self.load_failure = Some(reason.to_owned());
        }
    }

    /// Keeps a web page the run's tab went to.
    pub(crate) fn note_visit(&mut self, tab: TabId, address: &str) {
        if self.owns(tab) {
            super::sources::remember(&mut self.visited, address);
        }
    }

    pub(crate) fn owns(&self, tab: TabId) -> bool {
        self.tab == tab || self.tab_set.as_ref().is_some_and(|set| set.contains(tab))
    }

    pub(crate) fn research_owns(&self, tab: TabId) -> bool {
        self.research.iter().any(|(id, _)| *id == tab)
    }

    fn close_research(&mut self, engine: &mut Engine) {
        for (tab, _) in self.research.drain(..) {
            engine.close(tab);
            if !engine.has_page(tab) {
                engine.set_container(tab, None);
            }
        }
    }

    pub(crate) fn visited(&self) -> &[String] {
        &self.visited
    }

    pub(crate) fn dispatch(
        &mut self,
        event: Event,
        engine: &mut Engine,
        tabs: &mut Tabs,
        visible: bool,
    ) -> Option<Event> {
        match event {
            Event::OpenResearch(addresses, reply) => {
                self.close_research(engine);
                if self.tab_set.is_none() || addresses.len() > sid_harness::model::MAX_READ_PAGES {
                    let _ = reply.send(Err(
                        "Background reading is unavailable for this request.".into()
                    ));
                    return None;
                }
                let container = tabs
                    .iter()
                    .find(|item| item.id == self.tab)
                    .and_then(|item| item.container.clone());
                let mut pages = Vec::new();
                for address in addresses {
                    let tab = tabs.reserve_id();
                    engine.set_container(tab, container.as_deref());
                    pages.push((tab, address));
                }
                self.research.clone_from(&pages);
                if reply.send(Ok(json!({}))).is_err() {
                    self.close_research(engine);
                    return None;
                }
                return Some(Event::ResearchPreload(pages));
            }
            Event::ResearchPage(index, request, reply) => {
                if let Some((tab, address)) = self.research.get(index) {
                    if !engine.has_page(*tab) {
                        let _ = reply.send(Err("The research page is still opening.".into()));
                        return Some(Event::ResearchPreload(vec![(*tab, address.clone())]));
                    }
                    engine.agent_request(*tab, request, reply);
                } else {
                    let _ = reply.send(Err("This research page has already closed.".into()));
                }
            }
            Event::CloseResearch => self.close_research(engine),
            Event::Tabs(reply) => {
                let list = self
                    .tab_set
                    .as_ref()
                    .map_or_else(Vec::new, |set| set.list(tabs, self.tab));
                let _ = reply.send(serde_json::to_value(list).map_err(|error| error.to_string()));
            }
            Event::TabAction(kind, reply) => return self.tab_action(kind, reply, engine, tabs),
            Event::SessionFetch(request, reply) => engine.session_fetch(self.tab, request, reply),
            Event::SessionLogin(url, reply) => engine.cookie_names(self.tab, &[url], reply),
            Event::Page(PageRequest::Frame, reply) => {
                if let Some(reason) = self.load_failure.take() {
                    let _ = reply.send(Ok(json!({ "loadFailure": reason })));
                } else if !self.navigating
                    && tabs
                        .iter()
                        .find(|tab| tab.id == self.tab)
                        .is_some_and(|tab| tab.address == NEW_TAB)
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
                if matches!(
                    request,
                    PageRequest::Mouse(_)
                        | PageRequest::Key(_)
                        | PageRequest::Paste(..)
                        | PageRequest::Type(_)
                        | PageRequest::Interact(_)
                ) && let Some(set) = self.tab_set.as_mut()
                {
                    set.mark_written(self.tab);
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
                let tab = tabs.iter().find(|tab| tab.id == self.tab);
                let blocked = match &command {
                    NavigationCommand::Back => tab.is_none_or(|tab| !tab.navigation.can_go_back),
                    NavigationCommand::Forward => {
                        tab.is_none_or(|tab| !tab.navigation.can_go_forward)
                    }
                    _ => false,
                };
                if blocked {
                    let why = if matches!(command, NavigationCommand::Forward) {
                        "The tab has no page to go forward to."
                    } else {
                        "The tab has no page to go back to."
                    };
                    let _ = reply.send(Err(why.into()));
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
                    let why = match &command {
                        NavigationCommand::Forward => "The tab has no page to go forward to.",
                        NavigationCommand::Back => "The tab has no page to go back to.",
                        _ => "The tab could not run that browser command.",
                    };
                    let _ = reply.send(Err(why.into()));
                }
            }
            Event::CursorWorld(world) => self.cursor_world = Some(world),
            Event::Paused(_) | Event::Awaiting(_) => {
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

/// The same enabled skills and connection metadata that a mission is offered.
pub(crate) fn resource_catalog(
    preferences: &BrowserPreferences,
    store: Option<crate::private_data::Store>,
) -> Vec<agent_home::ResourceInfo> {
    use sid_harness::resource::{ResourceKey, ResourceKind};

    let tools = tools::Tools::catalog(store).map_or_else(|_| Vec::new(), |(_, catalog)| catalog);
    let tools = tools.into_iter().map(|tool| agent_home::ResourceInfo {
        key: ResourceKey {
            kind: tool.kind,
            id: tool.id,
        },
        title: tool.title,
        description: tool
            .description
            .split(" Input schema:")
            .next()
            .unwrap_or_default()
            .to_owned(),
    });
    let skills = options::enabled_skills(preferences).map(|skill| agent_home::ResourceInfo {
        title: sid_harness::skill::title(&skill.name),
        key: ResourceKey {
            kind: ResourceKind::Skill,
            id: skill.name,
        },
        description: skill.description,
    });
    tools.chain(skills).collect()
}

/// What a run is begun with: the key, the person's choices and what their profile lets Sid use.
fn job(
    hub: &AgentHub,
    goal: String,
    chat: Chat,
    preferences: &BrowserPreferences,
    store: Option<crate::private_data::Store>,
    kit: Kit,
) -> Result<conduct::Job, String> {
    let options = options::RunOptions::new(hub.provider()?, hub.settings(), preferences, &kit.run);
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
        kit,
    })
}
