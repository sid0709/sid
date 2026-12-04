pub(crate) mod agent;
mod selection;
pub(crate) mod settings;
mod view;

use std::sync::mpsc;

use browser_core::TabId;
use gpui::{AppContext as _, Context, Entity, Focusable as _, ScrollHandle, Window};
use sid_harness::run::Question;

use crate::{address_bar::AddressBar, app, window::BrowserWindow};

use agent::{Command, Event, Run};

#[derive(Clone)]
enum Entry {
    User(String),
    Activity(String),
    Reply(String),
    Picture(agent::Picture),
}

pub(crate) struct Sidebar {
    pub open: bool,
    reveal: crate::chrome::motion::Reveal,
    pub input: Entity<AddressBar>,
    run: Option<Run>,
    selection: Option<gpui::Task<()>>,
    transcript: Vec<Entry>,
    questions: Vec<Question>,
    waiting: bool,
    history: Vec<Vec<Entry>>,
    history_open: bool,
    scroll: ScrollHandle,
}

impl Sidebar {
    pub(crate) fn new(cx: &mut Context<BrowserWindow>) -> Self {
        Self {
            open: false,
            reveal: Default::default(),
            input: cx.new(|cx| AddressBar::with_placeholder(cx, "", "Ask Sid to work in this tab")),
            run: None,
            selection: None,
            transcript: Vec::new(),
            questions: Vec::new(),
            waiting: false,
            history: Vec::new(),
            history_open: false,
            scroll: ScrollHandle::new(),
        }
    }

    pub(crate) fn set_open(&mut self, open: bool) {
        if self.open != open {
            self.reveal.set(open, std::time::Instant::now(), 0.26);
            self.open = open;
            self.history_open = false;
        }
    }

    pub(crate) fn width(&self, window_width: f32) -> f32 {
        self.expanded_width(window_width) * self.motion().0
    }

    pub(crate) fn expanded_width(&self, window_width: f32) -> f32 {
        (window_width - 320.)
            .clamp(296., 388.)
            .min(window_width * 0.65)
    }

    pub(crate) fn motion(&self) -> (f32, bool) {
        self.reveal.sample(std::time::Instant::now(), 0.26)
    }

    pub(crate) fn has_run(&self) -> bool {
        self.run.is_some() || self.selection.is_some()
    }

    pub(crate) fn working(&self) -> bool {
        self.has_run() && !self.waiting
    }

    fn append(&mut self, entry: Entry) {
        if matches!((&self.transcript.last(), &entry),
            (Some(Entry::Activity(previous)), Entry::Activity(current)) if previous == current)
        {
            return;
        }
        self.transcript.push(entry);
        self.scroll.scroll_to_bottom();
    }

    fn new_chat(&mut self) {
        if !self.transcript.is_empty() {
            self.history.push(std::mem::take(&mut self.transcript));
            if self.history.len() > 20 {
                self.history.remove(0);
            }
        }
        self.history_open = false;
    }

    fn restore_chat(&mut self, index: usize) {
        if !self.has_run() && index < self.history.len() {
            let selected = self.history.remove(index);
            self.new_chat();
            self.transcript = selected;
            self.scroll.scroll_to_bottom();
        }
    }

    fn cleanup(&mut self, engine: &mut engine_cef::Engine) {
        self.selection.take();
        if let Some(run) = self.run.take() {
            run.cleanup(engine);
        }
        self.waiting = false;
        self.questions.clear();
    }

    pub(crate) fn stop(&mut self, engine: &mut engine_cef::Engine, message: &str) {
        if self.has_run() {
            self.cleanup(engine);
            self.append(Entry::Reply(message.into()));
        }
    }

    pub(crate) fn report_load_failure(&mut self, tab: TabId, reason: &str) {
        if let Some(run) = &mut self.run {
            run.report_load_failure(tab, reason);
        }
    }

    pub(crate) fn follows_popup(&self, tab: TabId) -> bool {
        !self.waiting && self.run.as_ref().is_some_and(|run| run.follows_popup(tab))
    }
}

impl BrowserWindow {
    pub(crate) fn reveal_agent_settings(&mut self, cx: &mut Context<Self>) {
        let path = app::agent_config_path(cx);
        match settings::ensure_file(&path).and_then(|()| path.canonicalize()) {
            Ok(path) => cx.reveal_path(&path),
            Err(error) => {
                self.sidebar.append(Entry::Reply(format!(
                    "Could not open agent.toml in the file manager. {error}"
                )));
                cx.notify();
            }
        }
    }

    pub(crate) fn submit_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.sidebar.input.read(cx).text().trim().to_owned();
        if text.is_empty() || self.sidebar.selection.is_some() {
            return;
        }
        if self.full_run.is_some() {
            self.sidebar.append(Entry::Activity(
                "Open Full Agent to reply to or stop its active mission.".into(),
            ));
            cx.notify();
            return;
        }
        if self.sidebar.run.is_some()
            && let Some(question) = self.sidebar.questions.first()
        {
            if question.private {
                self.sidebar.append(Entry::Activity(
                    "Enter private information directly on the page, then choose Continue.".into(),
                ));
                cx.notify();
                return;
            }
            if question.needs_decision() {
                self.sidebar.append(Entry::Activity(
                    "Use the approval buttons to answer Sid’s request.".into(),
                ));
                cx.notify();
                return;
            }
            self.answer_agent(&question.id.clone(), text, None, cx);
        } else if self.sidebar.run.is_some() {
            self.sidebar.append(Entry::User(text.clone()));
            self.send_agent_command(Command::Message(text), cx);
        } else if let Some(tab) = self.tabs.active().map(|tab| tab.id) {
            let conversation = self
                .sidebar
                .transcript
                .iter()
                .rev()
                .filter_map(|entry| match entry {
                    Entry::User(text) => Some(format!(
                        "Person: {}",
                        text.chars().take(2000).collect::<String>()
                    )),
                    Entry::Reply(text) => Some(format!(
                        "Sid: {}",
                        text.chars().take(2000).collect::<String>()
                    )),
                    Entry::Activity(_) | Entry::Picture(_) => None,
                })
                .take(6)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n");
            self.dismiss_popup();
            self.sidebar.history_open = false;
            match Run::start(
                tab,
                text.clone(),
                conversation,
                &app::agent_config_path(cx),
                &self.profile,
                self.private_store(),
            ) {
                Ok(run) => {
                    self.sidebar.append(Entry::User(text));
                    self.sidebar
                        .append(Entry::Activity("Looking at the current tab".into()));
                    self.sidebar.run = Some(run);
                }
                Err(error) => {
                    if !matches!(self.sidebar.transcript.last(), Some(Entry::Reply(previous)) if previous == &error)
                    {
                        self.sidebar.append(Entry::Reply(error));
                    }
                    cx.notify();
                    return;
                }
            }
        }
        self.sidebar
            .input
            .update(cx, |input, cx| input.set_text("", cx));
        window.focus(&self.sidebar.input.read(cx).focus_handle(cx));
        cx.notify();
    }

    fn answer_agent(
        &mut self,
        id: &str,
        text: String,
        allow: Option<bool>,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self
            .sidebar
            .questions
            .iter()
            .position(|question| question.id == id)
        else {
            return;
        };
        self.sidebar.questions.remove(index);
        self.sidebar.append(Entry::User(text.clone()));
        self.send_agent_command(
            Command::Answer {
                id: id.to_owned(),
                text,
                allow,
            },
            cx,
        );
    }

    fn send_agent_command(&mut self, command: Command, cx: &mut Context<Self>) {
        if let Some(run) = &self.sidebar.run {
            if run.send(command).is_err() {
                self.stop_agent("Sid’s connection to the task closed.", cx);
            } else {
                self.sidebar.waiting = false;
                cx.notify();
            }
        }
    }

    pub(crate) fn stop_agent(&mut self, message: &str, cx: &mut Context<Self>) {
        let elapsed = self.sidebar.run.as_ref().map(Run::elapsed);
        self.sidebar.stop(&mut self.engine, message);
        if let Some(elapsed) = elapsed {
            self.record_agent_run(false, browser_core::RunOutcome::Stopped, elapsed);
        }
        cx.notify();
    }

    pub(crate) fn poll_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab_id) = self.sidebar.run.as_ref().map(|run| run.tab) else {
            return;
        };
        if self.full_agent || self.tabs.active().is_none_or(|tab| tab.id != tab_id) {
            self.stop_agent("Stopped because the active tab changed.", cx);
            return;
        }
        let mut updated = false;
        while let Some(run) = &mut self.sidebar.run {
            let event = match run.events.try_recv() {
                Ok(event) => event,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.stop_agent("Sid’s connection to the task closed.", cx);
                    break;
                }
            };
            match run.dispatch(event, &mut self.engine, &mut self.tabs, true) {
                None => {}
                Some(Event::TabChanged) => self.selection_changed(window, cx),
                Some(Event::Progress(message) | Event::Action(message)) => {
                    self.sidebar.append(Entry::Activity(message));
                    updated = true;
                }
                Some(Event::Resources(events)) => {
                    for event in events {
                        self.sidebar.append(Entry::Activity(format!(
                            "{} · {}",
                            event.title,
                            match event.status {
                                sid_harness::resource::ResourceStatus::Opened => "Opened",
                                sid_harness::resource::ResourceStatus::Started => "Running",
                                sid_harness::resource::ResourceStatus::Succeeded => "Succeeded",
                                sid_harness::resource::ResourceStatus::Failed => "Failed",
                            }
                        )));
                    }
                    updated = true;
                }
                Some(Event::Plan(_)) => {}
                Some(Event::Question(question)) => {
                    if !self
                        .sidebar
                        .questions
                        .iter()
                        .any(|item| item.id == question.id)
                    {
                        self.sidebar.questions.push(question);
                        self.sidebar.scroll.scroll_to_bottom();
                        updated = true;
                    }
                }
                Some(Event::Paused(message)) => {
                    self.sidebar.waiting = true;
                    if !message.is_empty() {
                        self.sidebar.append(Entry::Reply(message));
                    }
                    updated = true;
                }
                Some(Event::Picture(picture)) => {
                    self.sidebar.append(Entry::Picture(picture));
                    updated = true;
                }
                Some(Event::Finished(result)) => {
                    if let Some(run) = &self.sidebar.run {
                        let outcome = if result.is_ok() {
                            browser_core::RunOutcome::Completed
                        } else {
                            browser_core::RunOutcome::Failed
                        };
                        self.record_agent_run(false, outcome, run.elapsed());
                    }
                    let message = result.unwrap_or_else(|error| error);
                    self.sidebar.cleanup(&mut self.engine);
                    if !matches!(self.sidebar.transcript.last(), Some(Entry::Reply(previous) | Entry::Activity(previous)) if previous == &message)
                    {
                        self.sidebar.append(Entry::Reply(message));
                    }
                    updated = true;
                }
                Some(_) => unreachable!("browser events are handled by the run"),
            }
        }
        if updated {
            cx.notify();
        }
    }
}
