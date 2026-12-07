pub(crate) mod agent;
mod ask;
pub(crate) mod composer;
mod draft;
mod events;
mod key_card;
mod logs;
mod saved;
mod selection;
mod sources;
mod tools;
mod view;
pub(crate) mod words;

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
    /// The pages an answer drew on: a label and an address each.
    Sources(Vec<(String, String)>),
}

/// Open tabs the person gave the agent to read with their next request.
pub(crate) struct TabContext {
    pub count: usize,
    pub text: String,
}

pub(crate) struct Sidebar {
    /// Tabs to give the agent with the next request.
    pub tab_context: Option<TabContext>,
    /// The chat, or a tool the panel shows in its place.
    pub(crate) tool: tools::SideTool,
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
    /// What the run is held up by while it does not move (a model slow to answer), shown in the panel's header in
    /// place of "Working" and gone when the wait is over. Already said in the person's language.
    status: Option<String>,
    /// The run waits for the answer to its question, with nothing else left to do.
    awaiting: bool,
    /// The runs begun in the panel, counted: the ids of questions repeat from run to run.
    runs: u64,
    /// The cards of the chat that are answered later, counted.
    cards: u64,
    /// The chats kept on disk, the latest first, as the clock menu lists them (not the one on
    /// screen).
    history: Vec<saved::Summary>,
    history_open: bool,
    /// Where this profile keeps its chats; none in a private window, which keeps nothing.
    chats: Option<std::path::PathBuf>,
    /// The file of the chat on screen, once it has one.
    chat_id: Option<String>,
    /// When the chat on screen began, in seconds since 1970; zero while it is empty.
    started: u64,
    scroll: ScrollHandle,
    composer: composer::Composer,
    /// Whether there is a key to call a model with, as last looked.
    has_key: bool,
    /// The words of the conversation, which can be selected by dragging across them.
    words: words::Words,
}

impl Sidebar {
    pub(crate) fn new(cx: &mut Context<BrowserWindow>) -> Self {
        Self {
            tab_context: None,
            tool: Default::default(),
            open: false,
            reveal: Default::default(),
            // Up to eight lines, as many as the composer shows before it scrolls.
            input: cx.new(|cx| {
                AddressBar::with_placeholder(cx, "", crate::locale::t(IDLE)).multiline(8)
            }),
            run: None,
            selection: None,
            transcript: Vec::new(),
            chat: Chat::default(),
            confirmed: None,
            questions: Vec::new(),
            waiting: false,
            status: None,
            awaiting: false,
            runs: 0,
            cards: 0,
            history: Vec::new(),
            history_open: false,
            chats: None,
            chat_id: None,
            started: 0,
            scroll: ScrollHandle::new(),
            composer: composer::Composer::new(cx),
            has_key: false,
            words: words::Words::new(cx),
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
        let placeholder = crate::locale::t(if self.run.is_some() { BUSY } else { IDLE });
        self.input
            .update(cx, |input, cx| input.set_placeholder(placeholder, cx));
    }

    pub(crate) fn set_open(&mut self, open: bool) {
        if self.open != open {
            self.reveal.set(open, std::time::Instant::now(), 0.26);
            self.open = open;
            self.history_open = false;
            if !open {
                self.composer.cancel_voice();
            }
        }
    }

    pub(crate) fn cancel_voice(&mut self) {
        self.composer.cancel_voice();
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

    /// Says a line of what is happening in the chat.
    pub(crate) fn say(&mut self, text: impl Into<String>) {
        self.append(Entry::Activity(text.into()));
    }

    fn append(&mut self, entry: Entry) {
        if matches!((&self.transcript.last(), &entry),
            (Some(Entry::Activity(previous)), Entry::Activity(current)) if previous == current)
        {
            return;
        }
        let kept = matches!(entry, Entry::User(_) | Entry::Reply(_) | Entry::Sources(_));
        self.transcript.push(entry);
        self.scroll.scroll_to_bottom();
        if kept {
            self.keep();
        }
    }

    /// Where this profile's chats are kept, or none; the list of earlier chats is read from it.
    pub(crate) fn keep_in(&mut self, folder: Option<std::path::PathBuf>) {
        self.chats = folder;
        self.refresh_history();
    }

    /// Reads the list of earlier chats again, without the one on screen.
    fn refresh_history(&mut self) {
        self.history = match &self.chats {
            Some(folder) => saved::list(folder)
                .into_iter()
                .filter(|chat| Some(&chat.id) != self.chat_id.as_ref())
                .collect(),
            None => Vec::new(),
        };
    }

    /// Writes the chat on screen to its file, so that closing Sid or a crash loses none of it.
    /// Called when the person or the agent has said something, not at every line of activity.
    fn keep(&mut self) {
        let Some(folder) = &self.chats else {
            return;
        };
        let entries: Vec<_> = self.transcript.iter().filter_map(Entry::kept).collect();
        if !entries
            .iter()
            .any(|entry| matches!(entry, saved::Kept::User { .. }))
        {
            return;
        }
        let id = self.chat_id.get_or_insert_with(saved::new_id).clone();
        if self.started == 0 {
            self.started = saved::now();
        }
        let lines = self.chat.snapshot();
        let chat = saved::SavedChat::new(
            id,
            self.started,
            entries,
            lines.iter().map(saved::KeptLine::from),
        );
        if let Err(error) = saved::save(folder, &chat) {
            eprintln!("Sid: the chat could not be kept: {error}");
        }
    }

    fn new_chat(&mut self) {
        self.words.clear();
        self.composer.cancel_voice();
        self.keep();
        self.transcript.clear();
        self.chat = Chat::default();
        self.chat_id = None;
        self.started = 0;
        self.history_open = false;
        self.refresh_history();
    }

    /// Takes up an earlier chat from its file, with what the agent knew of it.
    fn restore_chat(&mut self, id: &str) {
        if self.has_run() {
            return;
        }
        self.keep();
        let loaded = self
            .chats
            .as_deref()
            .and_then(|folder| saved::load(folder, id));
        let Some(loaded) = loaded else {
            self.append(Entry::Activity(
                crate::locale::t("That chat could not be read.").into(),
            ));
            self.refresh_history();
            return;
        };
        self.words.clear();
        self.transcript = loaded.entries.into_iter().map(saved::Kept::entry).collect();
        self.chat = Chat::restored(loaded.lines.into_iter().map(Into::into).collect());
        self.chat_id = Some(loaded.id);
        self.started = loaded.started;
        self.history_open = false;
        self.refresh_history();
        self.scroll.scroll_to_bottom();
    }

    fn cleanup(&mut self, engine: &mut engine_cef::Engine, tabs: &mut browser_core::Tabs) {
        self.selection.take();
        if let Some(run) = self.run.take() {
            run.cleanup(engine, tabs);
        }
        self.waiting = false;
        self.status = None;
        self.awaiting = false;
        self.questions.clear();
        self.settle_drafts();
    }

    pub(crate) fn stop(
        &mut self,
        engine: &mut engine_cef::Engine,
        tabs: &mut browser_core::Tabs,
        message: &str,
    ) {
        if self.has_run() {
            self.cleanup(engine, tabs);
            self.append(Entry::Reply(message.into()));
        }
    }

    pub(crate) fn report_load_failure(&mut self, tab: TabId, reason: &str) {
        if let Some(run) = &mut self.run {
            run.report_load_failure(tab, reason);
        }
    }

    /// A tab went to `address`: the run on it keeps it as a source.
    pub(crate) fn note_visit(&mut self, tab: TabId, address: &str) {
        if let Some(run) = &mut self.run {
            run.note_visit(tab, address);
        }
    }

    pub(crate) fn follows_popup(&self, tab: TabId) -> bool {
        !self.waiting && self.run.as_ref().is_some_and(|run| run.follows_popup(tab))
    }

    pub(crate) fn owns_tab(&self, tab: TabId) -> bool {
        self.run.as_ref().is_some_and(|run| run.owns(tab))
    }

    pub(crate) fn research_owns(&self, tab: TabId) -> bool {
        self.run.as_ref().is_some_and(|run| run.research_owns(tab))
    }
}

impl BrowserWindow {
    pub(crate) fn open_agent_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_builtin("sid://settings/agent", window, cx);
    }

    pub(crate) fn submit_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.sidebar.input.read(cx).text().trim().to_owned();
        if text.is_empty() || self.sidebar.selection.is_some() || !self.uses_ai() {
            return;
        }
        self.sidebar.composer.cancel_voice();
        if self.full_run.is_some() {
            self.sidebar.append(Entry::Activity(
                crate::locale::t("Open Full Agent to reply to or stop its active mission.").into(),
            ));
            cx.notify();
            return;
        }
        if self.sidebar.run.is_some()
            && let Some(question) = self.sidebar.questions.first()
        {
            if question.needs_decision() {
                self.sidebar.append(Entry::Activity(
                    crate::locale::t("Use the approval buttons to answer Sid’s request.").into(),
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
        let occupied = self.background_run_owns(tab);
        if occupied || !self.run_slot_available() {
            self.sidebar.append(Entry::Activity(
                crate::locale::t(if occupied {
                    "This tab already has an agent task."
                } else {
                    "All background run slots are in use."
                })
                .into(),
            ));
            cx.notify();
            return false;
        }
        if cx.global::<AgentHub>().provider().is_err() {
            self.sidebar.has_key = false;
            self.sidebar.append(Entry::User(text.clone()));
            self.sidebar.append(Entry::NeedsKey { task: text });
            return true;
        }
        let kit = self.vault_kit(cx);
        let context = self.sidebar.tab_context.take();
        let goal = match &context {
            Some(context) => format!(
                "{text}\n\nThe person gave these open tabs to read as reference; use what they say, and say which tab a fact comes from:\n\n{}",
                context.text
            ),
            None => text.clone(),
        };
        match Run::start(
            tab,
            goal,
            self.sidebar.chat.clone(),
            cx.global::<AgentHub>(),
            &self.profile,
            self.private_store(),
            kit,
        ) {
            Ok(run) => {
                self.sidebar.append(Entry::User(text));
                if let Some(context) = context {
                    self.sidebar.append(Entry::Activity(crate::locale::phrase(
                        if context.count == 1 {
                            "Reading {} tab given as reference"
                        } else {
                            "Reading {} tabs given as reference"
                        },
                        &[&context.count],
                    )));
                }
                self.sidebar.append(Entry::Activity(
                    crate::locale::t("Looking at the current tab").into(),
                ));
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
            self.stop_agent(crate::locale::t("Sid’s connection to the task closed."), cx);
            return false;
        }
        cx.notify();
        true
    }

    pub(crate) fn stop_agent(&mut self, message: &str, cx: &mut Context<Self>) {
        let elapsed = self.sidebar.run.as_ref().map(Run::elapsed);
        self.sidebar.stop(&mut self.engine, &mut self.tabs, message);
        if let Some(elapsed) = elapsed {
            self.record_agent_run(false, browser_core::RunOutcome::Stopped, elapsed);
        }
        cx.notify();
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
