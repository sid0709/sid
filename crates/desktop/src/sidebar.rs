mod agent;
mod settings;
mod view;

use std::{sync::mpsc, time::Instant};

use browser_core::{EngineEvent, TabId};
use engine_cef::PageRequest;
use gpui::{AppContext as _, Context, Entity, Focusable as _, ScrollHandle, Window};
use serde_json::json;
use sid_harness::run::Question;

use crate::{address_bar::AddressBar, app, window::BrowserWindow};

use agent::{Command, Event, Run};

#[derive(Clone)]
enum Entry {
    User(String),
    Activity(String),
    Reply(String),
}

pub(crate) struct Sidebar {
    pub open: bool,
    pub input: Entity<AddressBar>,
    run: Option<Run>,
    transcript: Vec<Entry>,
    questions: Vec<Question>,
    waiting: bool,
    history: Vec<Vec<Entry>>,
    history_open: bool,
    scroll: ScrollHandle,
    pressed_mouse: Option<serde_json::Value>,
    last_input: Option<Instant>,
}

impl Sidebar {
    pub(crate) fn new(cx: &mut Context<BrowserWindow>) -> Self {
        Self {
            open: false,
            input: cx.new(|cx| AddressBar::with_placeholder(cx, "", "Ask Sid to work in this tab")),
            run: None,
            transcript: Vec::new(),
            questions: Vec::new(),
            waiting: false,
            history: Vec::new(),
            history_open: false,
            scroll: ScrollHandle::new(),
            pressed_mouse: None,
            last_input: None,
        }
    }

    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
        self.history_open = false;
    }

    pub(crate) fn width(&self, window_width: f32) -> f32 {
        if self.open {
            (window_width - 320.).clamp(296., 396.)
        } else {
            0.
        }
    }

    pub(crate) fn working(&self) -> bool {
        self.run.is_some() && !self.waiting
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
        if self.run.is_none() && index < self.history.len() {
            let selected = self.history.remove(index);
            self.new_chat();
            self.transcript = selected;
            self.scroll.scroll_to_bottom();
        }
    }

    fn cleanup(&mut self, engine: &mut engine_cef::Engine) {
        if let Some(run) = self.run.take() {
            let tab = run.tab;
            let world = run.cursor_world;
            drop(run);
            if let Some(mut mouse) = self.pressed_mouse.take() {
                mouse["type"] = json!("mouseReleased");
                mouse["buttons"] = json!(0);
                engine.agent_request(tab, PageRequest::Mouse(mouse), mpsc::channel().0);
            }
            if let Some(world) = world {
                engine.agent_request(tab, PageRequest::Cursor(world, None), mpsc::channel().0);
            }
        }
        self.waiting = false;
        self.questions.clear();
        self.last_input = None;
    }

    pub(crate) fn stop(&mut self, engine: &mut engine_cef::Engine, message: &str) {
        if self.run.is_some() {
            self.cleanup(engine);
            self.append(Entry::Reply(message.into()));
        }
    }

    pub(crate) fn follows_popup(&self, tab: TabId) -> bool {
        self.run.as_ref().is_some_and(|run| run.tab == tab)
            && !self.waiting
            && self
                .last_input
                .is_some_and(|at| at.elapsed().as_millis() < 650)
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
        if text.is_empty() {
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
            if question.allows.is_some() || question.vault.is_some() {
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
                    Entry::Activity(_) => None,
                })
                .take(6)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect::<Vec<_>>()
                .join("\n");
            self.dismiss_popup();
            self.sidebar.history_open = false;
            match Run::start(tab, text.clone(), conversation, &app::agent_config_path(cx)) {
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
        self.sidebar.stop(&mut self.engine, message);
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
        while let Some(run) = &self.sidebar.run {
            let event = match run.events.try_recv() {
                Ok(event) => event,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.stop_agent("Sid’s connection to the task closed.", cx);
                    break;
                }
            };
            match event {
                Event::Page(PageRequest::Frame, reply) if self.shows_start_page() => {
                    let _ = reply.send(Ok(json!({ "startPage": true })));
                }
                Event::Page(request, reply) => {
                    if matches!(&request, PageRequest::Mouse(_) | PageRequest::Key(_)) {
                        self.sidebar.last_input = Some(Instant::now());
                    }
                    if let PageRequest::Mouse(mouse) = &request {
                        match mouse["type"].as_str() {
                            Some("mousePressed") => {
                                self.sidebar.pressed_mouse = Some(mouse.clone())
                            }
                            Some("mouseReleased") => self.sidebar.pressed_mouse = None,
                            _ => {}
                        }
                    }
                    self.engine.agent_request(tab_id, request, reply);
                }
                Event::Navigate(command, reply) => {
                    let success = if self.engine.command(tab_id, command.clone()) {
                        true
                    } else if let browser_core::NavigationCommand::Load(url) = command {
                        self.tabs.apply(EngineEvent::Address(tab_id, url));
                        self.tabs.apply(EngineEvent::Title(tab_id, String::new()));
                        self.selection_changed(window, cx);
                        true
                    } else {
                        false
                    };
                    let _ = reply.send(if success {
                        Ok(json!({}))
                    } else {
                        Err("The tab has no page to go back to.".into())
                    });
                }
                Event::CursorWorld(world) => {
                    if let Some(run) = &mut self.sidebar.run {
                        run.cursor_world = Some(world);
                    }
                }
                Event::Progress(message) | Event::Action(message) => {
                    self.sidebar.append(Entry::Activity(message));
                    updated = true;
                }
                Event::Question(question) => {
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
                Event::Paused(message) => {
                    self.sidebar.waiting = true;
                    if !message.is_empty() {
                        self.sidebar.append(Entry::Reply(message));
                    }
                    updated = true;
                }
                Event::Finished(message) => {
                    self.sidebar.cleanup(&mut self.engine);
                    if !matches!(self.sidebar.transcript.last(), Some(Entry::Reply(previous) | Entry::Activity(previous)) if previous == &message)
                    {
                        self.sidebar.append(Entry::Reply(message));
                    }
                    updated = true;
                }
            }
        }
        if updated {
            cx.notify();
        }
    }
}
