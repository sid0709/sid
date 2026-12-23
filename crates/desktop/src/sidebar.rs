pub(crate) mod agent;
mod ask;
mod browser_data;
pub(crate) mod composer;
mod conversations;
mod copy;
mod draft;
mod events;
mod full_view;
mod glance;
mod key_card;
mod logs;
mod mission;
#[cfg(unix)]
mod relay;
mod reminders;
mod remembered;
mod saved;
mod selection;
mod sources;
mod submit;
#[cfg(test)]
mod tests;
mod timer;
mod today;
mod tools;
mod view;
pub(crate) mod words;

use browser_core::TabId;
use gpui::{AppContext as _, Context, Entity, Focusable as _, ScrollHandle, Window};
use sid_harness::{
    mission::{Change, MissionHost},
    run::Question,
};

use crate::{address_bar::AddressBar, agent_settings::AgentHub, window::BrowserWindow};

use agent::{Chat, Event, Run, RunCommand};
use draft::Draft;
pub(crate) use full_view::{FullMissions, full_participation};
pub(crate) use glance::{Glance, Pulse};

/// What the empty field asks for, and while a run is on.
const IDLE: &str = "Ask Sid to do something on this page";
const BUSY: &str = "Tell Sid something while it works";

/// The room the panel takes when it is open: the canvas's card, 400 px wide while the window has
/// room for it, and the room its box keeps round it on both sides.
fn box_width(window_width: f32) -> f32 {
    (window_width - 320.)
        .clamp(296., f32::from(design_tokens::agent::WIDTH))
        .min(window_width * 0.65)
        + 2. * f32::from(design_tokens::agent::ROOM)
}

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
    /// What the Memory Vault's writer changed after a run.
    Remembered(Vec<sid_harness::mission::MemoryLine>),
    /// The pages an answer drew on: a label and an address each.
    Sources(Vec<(String, String)>),
    /// How long a task took, from the moment it was sent to the moment it ended, in
    /// milliseconds, and how it ended.
    Took {
        millis: u64,
        how: timer::How,
        /// What the task's run counted it cost on OpenRouter, in dollars; nought when it
        /// counted nothing (a plan, a model server of the person's own, a stop before it ended).
        cost: f64,
    },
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
    /// The question whose answer the person types in the field, after its card's row for their own words.
    answering: Option<String>,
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
    /// A task ended since the header last asked what the OpenRouter key spent.
    spend_due: std::cell::Cell<bool>,
    scroll: ScrollHandle,
    composer: composer::Composer,
    /// Whether there is a key to call a model with, as last looked.
    has_key: bool,
    /// The words of the conversation, which can be selected by dragging across them.
    words: words::Words,
    /// The count of the task that is on, or of the one that ended last.
    timer: timer::TaskTimer,
    /// The message whose copy button was pressed last, for the moment it says so.
    copied: Option<copy::Copied>,
    /// The number of the chat on screen (`conversations`), and the last number given to one.
    serial: u64,
    next_serial: u64,
    /// The tabs the chat on screen belongs to: the one it began in, and those its runs went to.
    belongs: Vec<TabId>,
    /// The chats of the window's other tabs, their runs going on out of sight.
    parked: Vec<conversations::Conversation>,
    /// A waiting chat is swapped in for a moment (`BrowserWindow::with_chat`).
    holding: bool,
    /// The missions of the window's chats, one each (`mission.rs`).
    missions: MissionHost,
    /// The images of the pictures runs made, by the file a mission's change names.
    pictures: std::collections::HashMap<std::path::PathBuf, std::sync::Arc<gpui::RenderImage>>,
    /// The mission of the chat on screen.
    mission: String,
}

impl Sidebar {
    pub(crate) fn new(cx: &mut Context<BrowserWindow>) -> Self {
        let mut missions = MissionHost::new(None);
        let mission = missions.open();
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
            answering: None,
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
            spend_due: std::cell::Cell::new(false),
            scroll: ScrollHandle::new(),
            composer: composer::Composer::new(cx),
            has_key: false,
            words: words::Words::new(cx),
            timer: timer::TaskTimer::default(),
            copied: None,
            serial: 0,
            next_serial: 0,
            belongs: Vec::new(),
            parked: Vec::new(),
            holding: false,
            missions,
            pictures: Default::default(),
            mission,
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

    /// The room the panel takes when it is open, in a window `window_width` wide.
    pub(crate) fn expanded_width(&self, window_width: f32) -> f32 {
        box_width(window_width)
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

    /// The runs the mission of the chat on screen has begun: its questions carry this number.
    fn leg(&self) -> u32 {
        self.missions
            .snapshot(&self.mission)
            .map_or(0, |mission| mission.leg)
    }

    /// The person told the run something: a run that waited for them goes on.
    fn told(&mut self) {
        self.waiting = false;
        self.awaiting = false;
    }

    /// The chat on screen starts over as a new mission; its runs are counted from the start again, as the
    /// mission's are.
    fn new_mission(&mut self) {
        self.missions.close(&self.mission);
        self.mission = self.missions.open();
        self.runs = 0;
    }

    /// Whether the chat on screen has nothing in it yet: no line, no task and no thread.
    fn is_blank(&self) -> bool {
        self.transcript.is_empty() && !self.has_run() && self.chat.is_empty()
    }

    /// The last thing the chat on screen said of a task, such as why it could not begin.
    fn last_line(&self) -> Option<String> {
        self.transcript.iter().rev().find_map(|entry| match entry {
            Entry::Activity(text) | Entry::Reply(text) => Some(text.clone()),
            _ => None,
        })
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
        let kept = matches!(
            entry,
            Entry::User(_) | Entry::Reply(_) | Entry::Sources(_) | Entry::Took { .. }
        );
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

    /// Reads the list of earlier chats again, without the one on screen or those of other tabs.
    fn refresh_history(&mut self) {
        self.history = match &self.chats {
            Some(folder) => saved::list(folder)
                .into_iter()
                .filter(|chat| Some(&chat.id) != self.chat_id.as_ref())
                .filter(|chat| !self.parked_chat_ids().any(|id| id == chat.id))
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
        self.copied = None;
        self.timer = timer::TaskTimer::default();
        self.composer.cancel_voice();
        self.keep();
        self.transcript.clear();
        self.chat = Chat::default();
        self.new_mission();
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
        self.copied = None;
        self.timer = timer::TaskTimer::default();
        self.transcript = loaded.entries.into_iter().map(saved::Kept::entry).collect();
        self.chat = Chat::restored(loaded.lines.into_iter().map(Into::into).collect());
        self.new_mission();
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
        self.end_run();
    }

    /// What the end of a run leaves in the chat on screen: no question open, no wait, no status
    /// and no draft being checked.
    fn end_run(&mut self) {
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
            self.end_task(timer::How::Stopped);
            let mission = self.mission.clone();
            self.missions.record(
                &mission,
                Change::Stopped {
                    message: message.into(),
                },
            );
        }
    }

    // What follows asks the runs of every chat of the window, on screen or not.

    pub(crate) fn report_load_failure(&mut self, tab: TabId, reason: &str) {
        for run in self.every_run_mut() {
            run.report_load_failure(tab, reason);
        }
    }

    /// A tab went to `address`: the run on it keeps it as a source.
    pub(crate) fn note_visit(&mut self, tab: TabId, address: &str) {
        for run in self.every_run_mut() {
            run.note_visit(tab, address);
        }
    }

    /// Whether a run that is not held up just made the page of `tab` open a popup.
    pub(crate) fn follows_popup(&self, tab: TabId) -> bool {
        // A run that waits for the person said so in its chat, on screen or not.
        (!self.waiting && self.run.as_ref().is_some_and(|run| run.follows_popup(tab)))
            || self.parked_follows_popup(tab)
    }

    pub(crate) fn owns_tab(&self, tab: TabId) -> bool {
        self.every_run().any(|run| run.owns(tab))
    }

    pub(crate) fn research_owns(&self, tab: TabId) -> bool {
        self.every_run().any(|run| run.research_owns(tab))
    }
}
