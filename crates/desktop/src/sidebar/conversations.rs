//! The chats of a window's tabs. Each tab has a chat of its own, and the panel shows the one of
//! the tab in front. A run belongs to the chat it began in: when the person goes to another tab,
//! the run goes on in its own tab, out of sight, and its chat with it; it is all there again when
//! they come back. The tabs a run opened and went to belong to its chat too.
//!
//! The chat on screen lives in the fields of `Sidebar` that the panel draws. The others wait as
//! `Conversation`s, and are swapped in to be shown, or for a moment to hear what their run says.

use std::collections::HashMap;

use agent_home::run_card::Open;
use browser_core::TabId;
use gpui::{Context, Task};
use sid_harness::run::Question;

use super::{Chat, Entry, Run, Sidebar, scroll::Scroll, timer};
use crate::window::BrowserWindow;

/// A chat that is not on screen, with everything the panel would show of it.
#[derive(Default)]
pub(super) struct Conversation {
    serial: u64,
    belongs: Vec<TabId>,
    run: Option<Run>,
    selection: Option<Task<()>>,
    transcript: Vec<Entry>,
    chat: Chat,
    confirmed: Option<usize>,
    questions: Vec<Question>,
    waiting: bool,
    status: Option<String>,
    awaiting: bool,
    runs: u64,
    chat_id: Option<String>,
    started: u64,
    timer: timer::TaskTimer,
    opened: HashMap<usize, Open>,
    scroll: Scroll,
    /// Its mission in the window's host (`mission.rs`).
    mission: String,
}

/// What the panel does when a tab comes to the front.
#[derive(Debug, PartialEq, Eq)]
enum Follow {
    /// The chat on screen is the tab's already.
    Stay,
    /// The chat on screen belongs to no tab yet: it becomes the tab's.
    Adopt,
    /// The tab's chat waits at this place in the list: it comes on screen.
    Take(usize),
    /// The tab has no chat: a new one begins.
    Begin,
}

/// Which chat the tab coming to the front gets: the one on screen when it `claims` the tab, the
/// waiting one that does, the one on screen when it has no tab yet, or a new one.
fn choose(claims: bool, has_tabs: bool, waiting: Option<usize>) -> Follow {
    match (claims, waiting) {
        (true, _) => Follow::Stay,
        (false, Some(at)) => Follow::Take(at),
        (false, None) if !has_tabs => Follow::Adopt,
        (false, None) => Follow::Begin,
    }
}

impl Conversation {
    fn claims(&self, tab: TabId) -> bool {
        self.belongs.contains(&tab) || self.run.as_ref().is_some_and(|run| run.owns(tab))
    }

    /// Whether there is anything to come back to: a task going on, or something said.
    fn worth_keeping(&self) -> bool {
        self.run.is_some() || self.selection.is_some() || !self.transcript.is_empty()
    }
}

impl Sidebar {
    /// Puts `other` on screen, and the chat that was there in `other`.
    fn swap_conversation(&mut self, other: &mut Conversation) {
        use std::mem::swap;
        swap(&mut self.serial, &mut other.serial);
        swap(&mut self.belongs, &mut other.belongs);
        swap(&mut self.run, &mut other.run);
        swap(&mut self.selection, &mut other.selection);
        swap(&mut self.transcript, &mut other.transcript);
        swap(&mut self.chat, &mut other.chat);
        swap(&mut self.confirmed, &mut other.confirmed);
        swap(&mut self.questions, &mut other.questions);
        swap(&mut self.waiting, &mut other.waiting);
        swap(&mut self.status, &mut other.status);
        swap(&mut self.awaiting, &mut other.awaiting);
        swap(&mut self.runs, &mut other.runs);
        swap(&mut self.chat_id, &mut other.chat_id);
        swap(&mut self.started, &mut other.started);
        swap(&mut self.timer, &mut other.timer);
        swap(&mut self.opened, &mut other.opened);
        swap(&mut self.scroll, &mut other.scroll);
        swap(&mut self.mission, &mut other.mission);
    }

    /// Swaps the chat on screen with the waiting one at `index`. Done twice, it puts both back.
    pub(super) fn swap_parked(&mut self, index: usize) {
        let mut other = std::mem::take(&mut self.parked[index]);
        self.swap_conversation(&mut other);
        self.parked[index] = other;
    }

    /// Whether the chat on screen is the one of `tab`.
    fn claims(&self, tab: TabId) -> bool {
        self.belongs.contains(&tab) || self.run.as_ref().is_some_and(|run| run.owns(tab))
    }

    /// Puts the chat of tab `tab` on screen when it is not there yet: the one the tab belongs to,
    /// or a new one. The chat that was on screen waits for its own tabs, its run going on. Whether
    /// the chat on screen changed.
    pub(crate) fn follow_tab(&mut self, tab: TabId) -> bool {
        let waiting = self.parked.iter().position(|chat| chat.claims(tab));
        let mut next = match choose(self.claims(tab), !self.belongs.is_empty(), waiting) {
            // A tab the run on screen went to is the chat's from now on; the first tab the panel
            // follows takes the chat on screen.
            Follow::Stay | Follow::Adopt => {
                if !self.belongs.contains(&tab) {
                    self.belongs.push(tab);
                }
                return false;
            }
            Follow::Take(at) => self.parked.swap_remove(at),
            Follow::Begin => {
                self.next_serial += 1;
                Conversation {
                    serial: self.next_serial,
                    mission: self.missions.open(),
                    ..Conversation::default()
                }
            }
        };
        if !next.belongs.contains(&tab) {
            next.belongs.push(tab);
        }
        self.keep();
        self.swap_conversation(&mut next);
        if next.worth_keeping() {
            self.parked.push(next);
        } else {
            self.missions.close(&next.mission);
        }
        self.words.clear();
        self.copied = None;
        self.history_open = false;
        self.composer.cancel_voice();
        self.refresh_history();
        true
    }

    /// The serial number of the chat on screen, which a task that answers later finds it by.
    pub(super) fn serial(&self) -> u64 {
        self.serial
    }

    /// The number of the chat whose mission is `mission`: the one on screen, or one that waits.
    pub(super) fn serial_of(&self, mission: &str) -> Option<u64> {
        if self.mission == mission {
            return Some(self.serial);
        }
        self.parked
            .iter()
            .find(|chat| chat.mission == mission)
            .map(|chat| chat.serial)
    }

    /// Where the waiting chat numbered `serial` is.
    pub(super) fn parked_index(&self, serial: u64) -> Option<usize> {
        self.parked.iter().position(|chat| chat.serial == serial)
    }

    /// The mission of the chat numbered `serial`, on screen or waiting, as the harness keeps it.
    pub(super) fn snapshot_of(
        &self,
        serial: u64,
    ) -> Option<&sid_harness::mission::MissionSnapshot> {
        let mission = if self.serial == serial {
            &self.mission
        } else {
            &self
                .parked
                .iter()
                .find(|chat| chat.serial == serial)?
                .mission
        };
        self.missions.snapshot(mission)
    }

    /// The tab a run of the chat on screen begins in: the tab in front when it is the chat's, as it is in the
    /// panel; else the last of the chat's tabs that is open, as for a mission of the Full Agent whose chat waits
    /// out of sight.
    pub(super) fn run_tab(&self, tabs: &browser_core::Tabs) -> Option<TabId> {
        let front = tabs.active().map(|tab| tab.id);
        front
            .filter(|tab| self.belongs.is_empty() || self.claims(*tab))
            .or_else(|| {
                let open = |tab: &&TabId| tabs.iter().any(|page| page.id == **tab);
                self.belongs.iter().rev().find(open).copied()
            })
    }

    /// The tab the person is shown for the chat on screen: the one its run works in, else the last of its tabs.
    pub(super) fn shown_tab(&self) -> Option<TabId> {
        self.run
            .as_ref()
            .map(|run| run.tab)
            .or_else(|| self.belongs.last().copied())
    }

    /// The serial numbers of the waiting chats with a run going on.
    pub(super) fn parked_runs(&self) -> Vec<u64> {
        self.parked
            .iter()
            .filter(|chat| chat.run.is_some())
            .map(|chat| chat.serial)
            .collect()
    }

    pub(super) fn running_tab(&self, serial: u64) -> Option<TabId> {
        let run = if self.serial == serial {
            self.run.as_ref()
        } else {
            self.parked.iter().find(|chat| chat.serial == serial)?.run.as_ref()
        };
        run.map(|run| run.tab)
    }

    /// Whether the chat numbered `serial`, on screen or waiting, has a run going on.
    pub(super) fn chat_running(&self, serial: u64) -> bool {
        (self.serial == serial && self.run.is_some())
            || self
                .parked
                .iter()
                .any(|chat| chat.serial == serial && chat.run.is_some())
    }

    /// Whether the run of a waiting chat, not held up, just made the page of `tab` open a popup.
    pub(super) fn parked_follows_popup(&self, tab: TabId) -> bool {
        self.parked.iter().any(|chat| {
            !chat.waiting && chat.run.as_ref().is_some_and(|run| run.follows_popup(tab))
        })
    }

    /// The chat ids of the waiting chats, which the list of earlier chats leaves out.
    pub(super) fn parked_chat_ids(&self) -> impl Iterator<Item = &str> {
        self.parked
            .iter()
            .filter_map(|chat| chat.chat_id.as_deref())
    }

    /// Every run of the window's chats, the one on screen first.
    pub(super) fn every_run(&self) -> impl Iterator<Item = &Run> {
        self.run
            .iter()
            .chain(self.parked.iter().filter_map(|chat| chat.run.as_ref()))
    }

    pub(super) fn every_run_mut(&mut self) -> impl Iterator<Item = &mut Run> {
        self.run
            .iter_mut()
            .chain(self.parked.iter_mut().filter_map(|chat| chat.run.as_mut()))
    }

    /// What the task of the chat numbered `serial`, on screen or waiting, has come to, or came to once it is over.
    pub(super) fn count_of(&self, serial: u64) -> Option<timer::Count> {
        let mut waiting = self.parked.iter();
        let timer = match self.serial == serial {
            true => &self.timer,
            false => &waiting.find(|chat| chat.serial == serial)?.timer,
        };
        timer.count()
    }

    /// The timer of each of the window's chats and the thread of that chat, the one on screen first.
    pub(super) fn every_timer(&mut self) -> impl Iterator<Item = (&mut timer::TaskTimer, &Chat)> {
        let waiting = self.parked.iter_mut();
        std::iter::once((&mut self.timer, &self.chat))
            .chain(waiting.map(|chat| (&mut chat.timer, &chat.chat)))
    }

    /// How many of the window's chats have a task going on: a run, or a question about words
    /// picked on a page.
    pub(crate) fn tasks_on(&self) -> usize {
        usize::from(self.has_run())
            + self
                .parked
                .iter()
                .filter(|chat| chat.run.is_some() || chat.selection.is_some())
                .count()
    }

    /// Whether any chat of the window, on screen or not, has a task going on.
    pub(crate) fn any_task(&self) -> bool {
        self.tasks_on() > 0
    }

    /// The pages runs work on that are not on screen: they are kept painting out of sight.
    pub(crate) fn run_pages(&self) -> Vec<TabId> {
        self.every_run().map(|run| run.tab).collect()
    }

    /// Forgets the tabs that closed. A chat none of whose tabs is open goes; its run, if it has
    /// one, is stopped first. The chat on screen is then a new one, until the panel follows the
    /// tab in front.
    pub(crate) fn forget_closed(
        &mut self,
        engine: &mut engine_cef::Engine,
        tabs: &mut browser_core::Tabs,
    ) {
        let open = |tab: &TabId, tabs: &browser_core::Tabs| tabs.iter().any(|page| page.id == *tab);
        let mut index = 0;
        while index < self.parked.len() {
            self.parked[index].belongs.retain(|tab| open(tab, tabs));
            let chat = &self.parked[index];
            let alive = !chat.belongs.is_empty()
                || chat
                    .run
                    .as_ref()
                    .is_some_and(|run| tabs.iter().any(|page| run.owns(page.id)));
            if alive {
                index += 1;
                continue;
            }
            self.swap_parked(index);
            self.stop(
                engine,
                tabs,
                crate::locale::t("Stopped because its tab closed."),
            );
            self.swap_parked(index);
            let gone = self.parked.swap_remove(index);
            self.missions.close(&gone.mission);
        }
        let had_tabs = !self.belongs.is_empty();
        self.belongs.retain(|tab| open(tab, tabs));
        let alive = !self.belongs.is_empty()
            || self
                .run
                .as_ref()
                .is_some_and(|run| tabs.iter().any(|page| run.owns(page.id)));
        if had_tabs && !alive {
            self.stop(
                engine,
                tabs,
                crate::locale::t("Stopped because its tab closed."),
            );
            self.keep();
            self.next_serial += 1;
            let mut fresh = Conversation {
                serial: self.next_serial,
                mission: self.missions.open(),
                ..Conversation::default()
            };
            self.swap_conversation(&mut fresh);
            // `fresh` holds the chat that went.
            self.missions.close(&fresh.mission);
            self.words.clear();
            self.copied = None;
            self.refresh_history();
        }
    }

    /// Stops the run working on page `page`, in whichever chat it is, and says `message` there.
    pub(crate) fn stop_run_on_page(
        &mut self,
        page: TabId,
        engine: &mut engine_cef::Engine,
        tabs: &mut browser_core::Tabs,
        message: &str,
    ) {
        if self.run.as_ref().is_some_and(|run| run.tab == page) {
            self.stop(engine, tabs, message);
            return;
        }
        if let Some(index) = self
            .parked
            .iter()
            .position(|chat| chat.run.as_ref().is_some_and(|run| run.tab == page))
        {
            self.swap_parked(index);
            self.stop(engine, tabs, message);
            self.swap_parked(index);
        }
    }

    /// Stops the runs of every chat, the one on screen and those waiting, with `message`.
    pub(crate) fn stop_all(
        &mut self,
        engine: &mut engine_cef::Engine,
        tabs: &mut browser_core::Tabs,
        message: &str,
    ) {
        for index in 0..self.parked.len() {
            self.swap_parked(index);
            self.stop(engine, tabs, message);
            self.swap_parked(index);
        }
        self.stop(engine, tabs, message);
    }
}

impl BrowserWindow {
    /// Runs `f` with the chat numbered `serial` on screen, and puts back the chat that was there.
    /// Nothing when that chat is gone. `f` does not change which chats there are.
    pub(crate) fn with_chat<R>(
        &mut self,
        serial: u64,
        f: impl FnOnce(&mut Self) -> R,
    ) -> Option<R> {
        if self.sidebar.serial == serial {
            return Some(f(self));
        }
        // One chat is swapped in at a time.
        if self.sidebar.holding {
            return None;
        }
        let index = self.sidebar.parked_index(serial)?;
        self.sidebar.swap_parked(index);
        self.sidebar.holding = true;
        let result = f(self);
        self.sidebar.holding = false;
        self.sidebar.swap_parked(index);
        Some(result)
    }

    /// The panel shows the chat of the tab in front, after the chats of closed tabs went. Not
    /// while a waiting chat is swapped in for a moment (`with_chat`): its run may change tabs.
    pub(crate) fn follow_active_chat(&mut self, cx: &mut Context<Self>) {
        if self.sidebar.holding {
            return;
        }
        self.sidebar.forget_closed(&mut self.engine, &mut self.tabs);
        let Some(tab) = self.tabs.active().map(|tab| tab.id) else {
            return;
        };
        if self.sidebar.follow_tab(tab) {
            cx.notify();
        }
    }

    /// Stops every run of the window's chats, with `message`.
    pub(crate) fn stop_every_agent(&mut self, message: &str, cx: &mut Context<Self>) {
        for serial in self.sidebar.parked_runs() {
            self.with_chat(serial, |browser| browser.stop_agent(message, cx));
        }
        if self.sidebar.has_run() {
            self.stop_agent(message, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_gets_its_own_chat_and_a_run_keeps_the_tabs_it_went_to() {
        // The chat on screen claims the tab (it began there, or its run went there).
        assert_eq!(choose(true, true, None), Follow::Stay);
        assert_eq!(choose(true, true, Some(2)), Follow::Stay);
        // The first tab the panel follows takes the chat on screen.
        assert_eq!(choose(false, false, None), Follow::Adopt);
        // A tab whose chat waits gets it back, also when the chat on screen lost its tabs.
        assert_eq!(choose(false, true, Some(1)), Follow::Take(1));
        assert_eq!(choose(false, false, Some(0)), Follow::Take(0));
        // Any other tab begins a chat of its own.
        assert_eq!(choose(false, true, None), Follow::Begin);
    }

    #[test]
    fn a_chat_is_worth_coming_back_to_once_something_was_said_or_is_going_on() {
        let mut chat = Conversation::default();
        assert!(!chat.worth_keeping());
        chat.transcript.push(Entry::User("Find a flight".into()));
        assert!(chat.worth_keeping());
    }

    #[test]
    fn a_chat_claims_the_tabs_it_belongs_to() {
        let mut tabs = browser_core::Tabs::default();
        let first = tabs.open("https://example.com/".into());
        let second = tabs.open("https://example.org/".into());
        let chat = Conversation {
            belongs: vec![first],
            ..Conversation::default()
        };
        assert!(chat.claims(first));
        assert!(!chat.claims(second));
    }
}
