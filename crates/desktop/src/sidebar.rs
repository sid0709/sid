pub(crate) mod agent;
mod ask;
pub(crate) mod composer;
mod draft;
mod key_card;
mod selection;
mod view;

use std::sync::mpsc;

use browser_core::TabId;
use gpui::{AppContext as _, Context, Entity, Focusable as _, ScrollHandle, Window};
use sid_harness::run::Question;

use crate::{address_bar::AddressBar, agent_settings::AgentHub, window::BrowserWindow};

use agent::{Chat, Command, Event, Run};
use draft::Draft;

/// What the empty field asks for, and while a run is on.
const IDLE: &str = "Ask Sid to do something on this page";
const BUSY: &str = "Tell Sid something while it works";

/// A task as a place for one line shows it: its first, with a mark that there is more.
fn first_line(task: &str) -> String {
    match task.split_once('\n') {
        Some((first, _)) => format!("{}…", first.trim_end()),
        None => task.to_owned(),
    }
}

#[derive(Clone)]
enum Entry {
    User(String),
    Activity(String),
    /// A line of what a run is doing, with more under it.
    Note {
        text: String,
        detail: String,
    },
    Reply(String),
    /// The answer a web search drafted, and how checking it on its page went.
    Draft(Draft),
    Picture(agent::Picture),
    /// A task that waits for a model key.
    NeedsKey {
        task: String,
    },
    /// A run's question for a detail of the person's, with a box to answer in.
    Ask(Box<ask::Ask>),
    /// The answers a run offers to keep.
    Offer(ask::Offer),
    /// The yes or no a run stopped on.
    Fact(ask::Fact),
}

pub(crate) struct Sidebar {
    pub open: bool,
    reveal: crate::chrome::motion::Reveal,
    pub input: Entity<AddressBar>,
    run: Option<Run>,
    selection: Option<gpui::Task<()>>,
    transcript: Vec<Entry>,
    /// What the chat on screen keeps of its runs, for the next one.
    chat: Chat,
    /// The draft of the run going on that the page confirmed, which its answer replaces.
    confirmed: Option<usize>,
    questions: Vec<Question>,
    waiting: bool,
    /// The run waits for the answer to its question, with nothing else left to do.
    awaiting: bool,
    /// The runs begun in the panel, counted: the ids of questions repeat from run to run.
    runs: u64,
    /// The cards of the chat that are answered later, counted.
    cards: u64,
    history: Vec<(Vec<Entry>, Chat)>,
    history_open: bool,
    scroll: ScrollHandle,
    composer: composer::Composer,
    /// Whether there is a key to call a model with, as last looked.
    has_key: bool,
}

impl Sidebar {
    pub(crate) fn new(cx: &mut Context<BrowserWindow>) -> Self {
        Self {
            open: false,
            reveal: Default::default(),
            // Up to eight lines, as many as the composer shows before it scrolls.
            input: cx.new(|cx| AddressBar::with_placeholder(cx, "", IDLE).multiline(8)),
            run: None,
            selection: None,
            transcript: Vec::new(),
            chat: Chat::default(),
            confirmed: None,
            questions: Vec::new(),
            waiting: false,
            awaiting: false,
            runs: 0,
            cards: 0,
            history: Vec::new(),
            history_open: false,
            scroll: ScrollHandle::new(),
            composer: composer::Composer::new(cx),
            has_key: false,
        }
    }

    /// Brings what the panel shows of the agent's settings, and of whether it works, up to date.
    pub(crate) fn follow_agent(
        &mut self,
        has_key: bool,
        listed_models: usize,
        cx: &mut Context<BrowserWindow>,
    ) {
        self.has_key = has_key;
        self.composer.picker.listed(listed_models, cx);
        let placeholder = if self.run.is_some() { BUSY } else { IDLE };
        self.input
            .update(cx, |input, cx| input.set_placeholder(placeholder, cx));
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
            self.history.push((
                std::mem::take(&mut self.transcript),
                std::mem::take(&mut self.chat),
            ));
            if self.history.len() > 20 {
                self.history.remove(0);
            }
        }
        self.history_open = false;
    }

    fn restore_chat(&mut self, index: usize) {
        if !self.has_run() && index < self.history.len() {
            let (transcript, chat) = self.history.remove(index);
            self.new_chat();
            self.transcript = transcript;
            self.chat = chat;
            self.scroll.scroll_to_bottom();
        }
    }

    fn cleanup(&mut self, engine: &mut engine_cef::Engine) {
        self.selection.take();
        if let Some(run) = self.run.take() {
            run.cleanup(engine);
        }
        self.waiting = false;
        self.awaiting = false;
        self.questions.clear();
        self.settle_drafts();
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
    pub(crate) fn open_agent_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_builtin("sid://settings/agent", window, cx);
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
        } else if let Some(tab) = self.tabs.active().map(|tab| tab.id)
            && !self.begin_agent_run(tab, text, cx)
        {
            return;
        }
        self.sidebar
            .input
            .update(cx, |input, cx| input.set_text("", cx));
        window.focus(&self.sidebar.input.read(cx).focus_handle(cx));
        cx.notify();
    }

    /// Sends a task that waited for a model key.
    fn start_waiting_task(&mut self, task: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar.has_run() || self.full_run.is_some() {
            return;
        }
        if let Some(tab) = self.tabs.active().map(|tab| tab.id)
            && self.begin_agent_run(tab, task, cx)
        {
            window.focus(&self.sidebar.input.read(cx).focus_handle(cx));
            cx.notify();
        }
    }

    /// Begins a run of `text` in the tab, or says in the chat why it cannot. Whether the chat
    /// took the task.
    fn begin_agent_run(&mut self, tab: TabId, text: String, cx: &mut Context<Self>) -> bool {
        self.dismiss_popup();
        self.sidebar.history_open = false;
        if cx.global::<AgentHub>().provider().is_err() {
            self.sidebar.has_key = false;
            self.sidebar.append(Entry::User(text.clone()));
            self.sidebar.append(Entry::NeedsKey { task: text });
            return true;
        }
        let kit = self.vault_kit(cx);
        match Run::start(
            tab,
            text.clone(),
            self.sidebar.chat.clone(),
            cx.global::<AgentHub>(),
            &self.profile,
            self.private_store(),
            kit,
        ) {
            Ok(run) => {
                self.sidebar.append(Entry::User(text));
                self.sidebar
                    .append(Entry::Activity("Looking at the current tab".into()));
                self.sidebar.runs += 1;
                self.sidebar.run = Some(run);
                true
            }
            Err(error) => {
                if !matches!(self.sidebar.transcript.last(), Some(Entry::Reply(previous)) if previous == &error)
                {
                    self.sidebar.append(Entry::Reply(error));
                }
                cx.notify();
                false
            }
        }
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

    /// Sends the run what the person says, which it goes on with.
    fn send_agent_command(&mut self, command: Command, cx: &mut Context<Self>) {
        if self.tell_agent(command, cx) {
            self.sidebar.waiting = false;
            self.sidebar.awaiting = false;
        }
    }

    /// Sends the run a command. Whether it took it.
    fn tell_agent(&mut self, command: Command, cx: &mut Context<Self>) -> bool {
        let Some(run) = &self.sidebar.run else {
            return false;
        };
        if run.send(command).is_err() {
            self.stop_agent("Sid’s connection to the task closed.", cx);
            return false;
        }
        cx.notify();
        true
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
                Some(Event::Question(question)) if ask::asks_detail(&question) => {
                    updated |= self.sidebar.add_ask(question, cx);
                }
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
                Some(Event::Awaiting(question)) => {
                    self.sidebar.await_answer(&question);
                    updated = true;
                }
                Some(Event::Resumed) => {
                    self.sidebar.waiting = false;
                    self.sidebar.awaiting = false;
                    updated = true;
                }
                Some(Event::Proposals(proposals)) => {
                    // A window with no vault keeps nothing, and is offered nothing to keep.
                    if self.keeps_vault() {
                        self.sidebar.add_offer(proposals);
                        updated = true;
                    }
                }
                Some(Event::Fact(question)) => {
                    self.sidebar.add_fact(question);
                    updated = true;
                }
                Some(Event::Paused(message)) => {
                    self.sidebar.waiting = true;
                    self.sidebar.awaiting = false;
                    if !message.is_empty() {
                        self.sidebar.append(Entry::Reply(message));
                    }
                    updated = true;
                }
                Some(Event::Picture(picture)) => {
                    self.sidebar.append(Entry::Picture(picture));
                    updated = true;
                }
                Some(Event::Note(note)) => {
                    self.sidebar.append(Entry::Note {
                        text: note.text,
                        detail: note.detail,
                    });
                    updated = true;
                }
                Some(Event::Draft(note)) => {
                    self.sidebar.show_draft(note);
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
                    let done = result.is_ok();
                    let message = result.unwrap_or_else(|error| error);
                    let confirmed = self.sidebar.confirmed.take().filter(|_| done);
                    self.sidebar.cleanup(&mut self.engine);
                    if confirmed.is_some_and(|index| self.sidebar.confirm_draft(index, &message)) {
                        // The page holds the answer already shown: it is not told again.
                    } else if !matches!(self.sidebar.transcript.last(), Some(Entry::Reply(previous) | Entry::Activity(previous)) if previous == &message)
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

#[cfg(test)]
mod tests {
    use super::first_line;

    #[test]
    fn a_task_of_many_lines_shows_its_first_where_one_fits() {
        assert_eq!(first_line("Open the docs"), "Open the docs");
        assert_eq!(
            first_line("Open the docs \nthen sum them up"),
            "Open the docs…"
        );
    }
}
