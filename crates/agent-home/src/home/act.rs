//! What the person does in Full Agent, sent to the window as a `LiveRequest`. For a mission it is the harness's
//! `Intent`, which `sid_harness::mission::intend` decides the same way for every view: the view says where the
//! person's words came from (the composer, a question's card) and never what they mean.

use gpui::{Context, EventEmitter, Focusable as _, Window};
use sid_harness::{
    mission::{AskAnswer, AskId, Intent, MadeFile, OfferId, PieceId},
    work::Handed,
};

use super::{AgentHome, SettingsPage, TodayAction};
use crate::files::Press;

#[derive(Clone, Debug, PartialEq)]
pub enum LiveRequest {
    /// A new mission, begun on these words, or on `files` alone. The window says how the files went (`files_went`,
    /// `files_came_back`).
    Start { goal: String, files: Vec<Handed> },
    /// What the person did in a mission, for the harness to decide, with the files that go with their words.
    Tell {
        mission: u64,
        intent: Intent,
        files: Vec<Handed>,
    },
    /// What the person did with a file of a mission's chat. The window says what came of it (`tell_of_file`).
    File {
        mission: u64,
        file: MadeFile,
        press: Press,
    },
    /// Show the picture at this place large.
    Picture {
        mission: u64,
        path: std::path::PathBuf,
    },
    /// Show the mission's tab in the browser, where its run goes on.
    OpenTab { mission: u64 },
    /// Show the page of a piece of its task: the tab the piece is worked on in or was left open in, when `piece` says
    /// which that is, else the page at `page`.
    OpenPiece {
        mission: u64,
        piece: Option<PieceId>,
        page: String,
    },
    /// Take the mission's card away; its chat stays with its tab.
    Dismiss { mission: u64 },
    /// Open a page an answer drew on, in the browser.
    OpenLink { address: String },
    /// What the person did with a line of the Today rail.
    Today {
        source: sid_harness::mission::agenda::Source,
        action: TodayAction,
    },
    /// A page of Settings, from the rail: where tasks are scheduled, or a calendar connected.
    Settings(SettingsPage),
    /// How much the person takes part in the missions to come, chosen under the composer: the app's setting.
    Participation(crate::Participation),
}

impl EventEmitter<LiveRequest> for AgentHome {}

impl AgentHome {
    fn tell(&mut self, mission: u64, intent: Intent, cx: &mut Context<Self>) {
        self.tell_with(mission, intent, Vec::new(), cx);
    }

    fn tell_with(
        &mut self,
        mission: u64,
        intent: Intent,
        files: Vec<Handed>,
        cx: &mut Context<Self>,
    ) {
        cx.emit(LiveRequest::Tell {
            mission,
            intent,
            files,
        });
        cx.notify();
    }

    /// Enter in a field: the detail's own field answers its question, the composer speaks to the mission shown or
    /// begins a new one. Its files go with the words, or by themselves.
    pub(crate) fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.detail.read(cx).focus_handle(cx).is_focused(window) {
            self.answer_detail(cx);
            return;
        }
        // The words wait for files that are still being looked at, or on their way with the words before.
        if self.files.read(cx).is_busy() {
            return;
        }
        let text = self.prompt.read(cx).text().trim().to_owned();
        if text.is_empty() && !self.files.read(cx).has_files() {
            self.focus_prompt(window, cx);
            return;
        }
        self.prompt.update(cx, |prompt, cx| prompt.set_text("", cx));
        let files = self.files.update(cx, |files, cx| files.go(cx));
        // The words are the answer to the question whose card sent the person here, while it is open.
        if let Some((mission, ask)) = self.answering.take()
            && self.asks_still(mission, &ask)
        {
            let answer = AskAnswer::Text { text };
            self.tell_with(mission, Intent::Answer { ask, answer }, files, cx);
            return;
        }
        match self.shown_key() {
            Some(mission) => self.tell_with(mission, Intent::Type { text }, files, cx),
            None => {
                cx.emit(LiveRequest::Start { goal: text, files });
                cx.notify();
            }
        }
    }

    /// The person answers a question's card in their own words: the composer takes them, for that question.
    pub(crate) fn answer_in_own_words(
        &mut self,
        mission: u64,
        ask: AskId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.pick(mission, cx);
        self.answering = Some((mission, ask));
        self.focus_prompt(window, cx);
    }

    /// Whether the composer's words are for this question now.
    pub(crate) fn answers_in_own_words(&self, mission: u64, ask: &AskId) -> bool {
        self.answering
            .as_ref()
            .is_some_and(|(of, id)| *of == mission && id == ask)
    }

    /// Whether the mission shown still asks this question.
    pub(crate) fn asks_still(&self, mission: u64, ask: &AskId) -> bool {
        self.shown()
            .filter(|shown| shown.key == mission)
            .is_some_and(|shown| shown.snapshot.open_ask(ask).is_some())
    }

    /// Begins a mission on words the view offers (a starter under the composer).
    pub(crate) fn start(&mut self, goal: &str, cx: &mut Context<Self>) {
        self.fresh = true;
        cx.emit(LiveRequest::Start {
            goal: goal.to_owned(),
            files: Vec::new(),
        });
        cx.notify();
    }

    /// The answer in the field of the card of the question for a detail.
    pub(crate) fn answer_detail(&mut self, cx: &mut Context<Self>) {
        let Some((mission, ask)) = self.detail_for.clone() else {
            return;
        };
        let text = self.detail.read(cx).text().trim().to_owned();
        if text.is_empty() {
            return;
        }
        let answer = AskAnswer::Detail {
            text,
            private: self.private,
        };
        self.tell(mission, Intent::Answer { ask, answer }, cx);
    }

    pub(crate) fn toggle_private(&mut self, cx: &mut Context<Self>) {
        self.private = !self.private;
        let private = self.private;
        self.detail
            .update(cx, |detail, cx| detail.set_masked(private, cx));
        cx.notify();
    }

    pub(crate) fn answer(
        &mut self,
        mission: u64,
        ask: AskId,
        answer: AskAnswer,
        cx: &mut Context<Self>,
    ) {
        self.tell(mission, Intent::Answer { ask, answer }, cx);
    }

    pub(crate) fn skip(&mut self, mission: u64, ask: AskId, cx: &mut Context<Self>) {
        self.tell(mission, Intent::Skip { ask }, cx);
    }

    pub(crate) fn fact(
        &mut self,
        mission: u64,
        question: String,
        yes: bool,
        cx: &mut Context<Self>,
    ) {
        self.tell(mission, Intent::Fact { question, yes }, cx);
    }

    pub(crate) fn keep(
        &mut self,
        mission: u64,
        offer: OfferId,
        keep: bool,
        cx: &mut Context<Self>,
    ) {
        self.tell(mission, Intent::Keep { offer, keep }, cx);
    }

    /// One of the intents that carry nothing but themselves: continue, stop, take over, give back.
    pub(crate) fn intend(&mut self, mission: u64, intent: Intent, cx: &mut Context<Self>) {
        self.tell(mission, intent, cx);
    }

    /// Runs a mission again on its first words: typed words begin a run in a mission that has none.
    pub(crate) fn run_again(&mut self, mission: u64, cx: &mut Context<Self>) {
        let request = self
            .missions
            .iter()
            .find(|shown| shown.key == mission)
            .and_then(|shown| shown.request().map(str::to_owned));
        if let Some(text) = request {
            self.pick(mission, cx);
            self.tell(mission, Intent::Type { text }, cx);
        }
    }

    pub(crate) fn open_tab(&mut self, mission: u64, cx: &mut Context<Self>) {
        cx.emit(LiveRequest::OpenTab { mission });
    }

    pub(crate) fn open_piece(
        &mut self,
        mission: u64,
        piece: Option<PieceId>,
        page: String,
        cx: &mut Context<Self>,
    ) {
        cx.emit(LiveRequest::OpenPiece {
            mission,
            piece,
            page,
        });
    }

    /// Opens or folds the list of the pieces at this line of the mission.
    pub(crate) fn open_crew(
        &mut self,
        mission: u64,
        line: usize,
        open: bool,
        cx: &mut Context<Self>,
    ) {
        if open {
            self.open_crews.insert((mission, line));
        } else {
            self.open_crews.remove(&(mission, line));
        }
        cx.notify();
    }

    pub(crate) fn dismiss(&mut self, mission: u64, cx: &mut Context<Self>) {
        cx.emit(LiveRequest::Dismiss { mission });
        cx.notify();
    }

    pub(crate) fn open_link(&mut self, address: String, cx: &mut Context<Self>) {
        cx.emit(LiveRequest::OpenLink { address });
    }

    /// The conversation shows this mission, and the composer speaks to it.
    pub(crate) fn pick(&mut self, mission: u64, cx: &mut Context<Self>) {
        self.picked = Some(mission);
        self.fresh = false;
        cx.notify();
    }

    /// The composer begins a new mission, beside those there are.
    pub(crate) fn new_mission(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.fresh = true;
        self.focus_prompt(window, cx);
    }

    pub(crate) fn toggle_trail(&mut self, mission: u64, cx: &mut Context<Self>) {
        self.trail = if self.trail == Some(mission) {
            None
        } else {
            Some(mission)
        };
        cx.notify();
    }
}
