//! What a run's vault work leaves in the chat: a question for a detail of the person's, as a card
//! with a box of its own; the answers a run offers to keep; and the yes or no a run stopped on.
//! Nothing is kept unless the person says so.

mod cards;

use gpui::{AppContext as _, Context, Entity};
use memory_vault::asks::{self, Answered, Reply};
use sid_harness::{learn::Proposal, run::Question};

use crate::{
    address_bar::AddressBar,
    locale::{phrase, t},
    window::BrowserWindow,
};

use super::{Command, Entry, Sidebar};

/// A run's question for a detail of the person's, which the run must not make up.
#[derive(Clone)]
pub(super) struct Ask {
    card: u64,
    /// The run that asked, counted: the ids of questions repeat from run to run.
    run: u64,
    question: Question,
    state: State,
    /// The run had nothing else left to do, and waited for this answer.
    waited: bool,
    /// What went wrong with the last answer, when something did.
    note: &'static str,
    keep_private: bool,
    field: Entity<AddressBar>,
}

#[derive(Clone)]
enum State {
    Open,
    /// Answered, with what the card says of the answer from then on.
    Answered(String),
    Skipped,
}

/// The answers a run offers to keep.
#[derive(Clone)]
pub(super) struct Offer {
    card: u64,
    answers: Vec<(Proposal, Keeping)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Keeping {
    Open,
    Saved,
    Skipped,
}

/// A yes-or-no question about the person that a run stopped on.
#[derive(Clone)]
pub(super) struct Fact {
    card: u64,
    question: String,
    pressed: bool,
    /// What was kept of the answer.
    saved: String,
}

impl Ask {
    /// The card as a line for the log: what was asked and whether it was answered. The answer
    /// itself is the person's, and stays out.
    pub(super) fn log_text(&self) -> String {
        let state = match &self.state {
            State::Open => "waiting for the person",
            State::Answered(_) => "answered",
            State::Skipped => "skipped",
        };
        format!("Question ({state}): {}", self.question.text)
    }
}

impl Offer {
    pub(super) fn log_text(&self) -> String {
        format!(
            "Offered to keep {} answer(s) in the vault",
            self.answers.len()
        )
    }
}

impl Fact {
    pub(super) fn log_text(&self) -> String {
        format!(
            "Yes or no ({}): {}",
            if self.pressed {
                "answered"
            } else {
                "waiting for the person"
            },
            self.question
        )
    }
}

/// Whether a question asks for a detail of the person's, which has a card with a box of its own.
pub(super) fn asks_detail(question: &Question) -> bool {
    !question.about.is_empty() && !question.needs_decision()
}

impl Sidebar {
    fn next_card(&mut self) -> u64 {
        self.cards += 1;
        self.cards
    }

    /// Puts the card of a question for a detail in the chat, once. Whether it is new.
    pub(super) fn add_ask(&mut self, question: Question, cx: &mut Context<BrowserWindow>) -> bool {
        let run = self.runs;
        if self.transcript.iter().any(
            |entry| matches!(entry, Entry::Ask(ask) if ask.run == run && ask.question.id == question.id),
        ) {
            return false;
        }
        let placeholder = if question.options.is_empty() {
            t("Your answer")
        } else {
            t("Or type your answer")
        };
        let field = cx.new(|cx| AddressBar::with_placeholder(cx, "", placeholder));
        field.update(cx, |field, cx| field.set_masked(question.private, cx));
        // Send can be pressed once something is typed.
        cx.observe(&field, |_, _, cx| cx.notify()).detach();
        let card = self.next_card();
        self.append(Entry::Ask(Box::new(Ask {
            card,
            run,
            keep_private: question.private,
            question,
            state: State::Open,
            waited: false,
            note: "",
            field,
        })));
        true
    }

    /// Marks the question a run waits for, with nothing else left to do.
    pub(super) fn await_answer(&mut self, question: &str) {
        self.waiting = true;
        self.awaiting = true;
        let run = self.runs;
        for entry in &mut self.transcript {
            if let Entry::Ask(ask) = entry
                && ask.run == run
                && ask.question.id == question
            {
                ask.waited = true;
            }
        }
    }

    pub(super) fn add_offer(&mut self, proposals: Vec<Proposal>) {
        let card = self.next_card();
        self.append(Entry::Offer(Offer {
            card,
            answers: proposals
                .into_iter()
                .map(|proposal| (proposal, Keeping::Open))
                .collect(),
        }));
    }

    /// Puts the buttons of a yes-or-no question in the chat, in place of its plain card.
    pub(super) fn add_fact(&mut self, question: String) {
        self.questions
            .retain(|asked| asked.needs_decision() || asked.text != question);
        let card = self.next_card();
        self.append(Entry::Fact(Fact {
            card,
            question,
            pressed: false,
            saved: String::new(),
        }));
    }

    fn ask_mut(&mut self, card: u64) -> Option<&mut Ask> {
        self.transcript.iter_mut().find_map(|entry| match entry {
            Entry::Ask(ask) if ask.card == card && matches!(ask.state, State::Open) => {
                Some(ask.as_mut())
            }
            _ => None,
        })
    }

    fn proposal_mut(&mut self, card: u64, at: usize) -> Option<&mut (Proposal, Keeping)> {
        self.transcript.iter_mut().find_map(|entry| match entry {
            Entry::Offer(offer) if offer.card == card => offer
                .answers
                .get_mut(at)
                .filter(|(_, keeping)| *keeping == Keeping::Open),
            _ => None,
        })
    }

    fn fact_mut(&mut self, card: u64) -> Option<&mut Fact> {
        self.transcript.iter_mut().find_map(|entry| match entry {
            Entry::Fact(fact) if fact.card == card && !fact.pressed => Some(fact),
            _ => None,
        })
    }

    // The cards of the chat on screen as the Full Agent finds them (`full_view.rs`): by the
    // question they answer, since its own cards are numbered apart.

    /// The open card of the run going on that asks the question `id` for a detail.
    pub(super) fn ask_card(&self, id: &str) -> Option<u64> {
        let run = self.runs;
        self.transcript.iter().find_map(|entry| match entry {
            Entry::Ask(ask)
                if ask.run == run && ask.question.id == id && matches!(ask.state, State::Open) =>
            {
                Some(ask.card)
            }
            _ => None,
        })
    }

    /// Keeps the answer on the open card `card` private, or not, as the person chose in the
    /// other view.
    pub(super) fn keep_ask_private(
        &mut self,
        card: u64,
        private: bool,
        cx: &mut Context<BrowserWindow>,
    ) {
        if let Some(ask) = self.ask_mut(card)
            && ask.keep_private != private
        {
            ask.keep_private = private;
            let field = ask.field.clone();
            field.update(cx, |field, cx| field.set_masked(private, cx));
        }
    }

    /// The card of the yes-or-no `question`, not answered yet.
    pub(super) fn fact_card(&self, question: &str) -> Option<u64> {
        self.transcript.iter().find_map(|entry| match entry {
            Entry::Fact(fact) if !fact.pressed && fact.question == question => Some(fact.card),
            _ => None,
        })
    }

    /// What was kept of the answer on the yes-or-no card `card`.
    pub(super) fn fact_saved(&self, card: u64) -> Option<String> {
        self.transcript.iter().find_map(|entry| match entry {
            Entry::Fact(fact) if fact.card == card => Some(fact.saved.clone()),
            _ => None,
        })
    }

    /// Where the answer offered with `title` and `text` waits to be kept: its card and place.
    pub(super) fn offered(&self, title: &str, text: &str) -> Option<(u64, usize)> {
        self.transcript.iter().find_map(|entry| match entry {
            Entry::Offer(offer) => offer
                .answers
                .iter()
                .position(|(proposal, keeping)| {
                    *keeping == Keeping::Open && proposal.title == title && proposal.text == text
                })
                .map(|at| (offer.card, at)),
            _ => None,
        })
    }
}

impl BrowserWindow {
    /// Answers a run's question for a detail, from its card: the vault keeps the answer under
    /// `Answers/`, where every later run finds it, and it goes to the run while it goes on, or on
    /// with the task once it has ended.
    fn answer_ask(&mut self, card: u64, option: Option<String>, cx: &mut Context<Self>) {
        let Some(ask) = self.sidebar.ask_mut(card) else {
            return;
        };
        let text = option.unwrap_or_else(|| ask.field.read(cx).text().to_owned());
        self.give_ask_answer(card, text, cx);
    }

    /// Answers the question for a detail on the card `card` with `text`, given in either view.
    /// What the chat says the person said, once it is kept; what went wrong, when it could not
    /// be; nothing when nothing was done.
    pub(super) fn give_ask_answer(
        &mut self,
        card: u64,
        text: String,
        cx: &mut Context<Self>,
    ) -> Option<Result<String, &'static str>> {
        let ask = self.sidebar.ask_mut(card)?;
        if text.trim().is_empty() {
            return None;
        }
        let (run, id, private) = (ask.run, ask.question.id.clone(), ask.keep_private);
        let (about, question) = (ask.question.about.clone(), ask.question.text.clone());
        if self.sidebar.run.is_none() && !self.sidebar_is_free() {
            return None;
        }
        let kept = match self.profile_vault(cx) {
            Some(vault) => vault.update(cx, |vault, cx| {
                vault.change(cx, |store| {
                    store.answer_detail(&about, &question, &text, private)
                })
            }),
            None => asks::answer_unkept(&about, &question, &text, private),
        };
        let answered = match kept {
            Ok(Some(answered)) => answered,
            Ok(None) => return None,
            Err(note) => {
                if let Some(ask) = self.sidebar.ask_mut(card) {
                    ask.note = note;
                    cx.notify();
                }
                return Some(Err(note));
            }
        };
        let Answered {
            card: kept,
            said,
            reply,
            follow_up,
        } = answered;
        if let Some(ask) = self.sidebar.ask_mut(card) {
            ask.note = "";
            ask.state = State::Answered(kept);
        }
        // What the vault says of an answer given privately names its title: Sid's words are the rest.
        let said = match said.strip_suffix(": given privately") {
            Some(title) if private => phrase("{}: given privately", &[&title]),
            _ => said,
        };
        self.sidebar.append(Entry::User(said.clone()));
        if self.sidebar.run.is_none() {
            self.go_on(follow_up, cx);
        } else {
            // The run that asked hears its answer under the question's id; a later one as news.
            let asked = run == self.sidebar.runs;
            let command = match reply {
                Reply::Text(text) if asked => Command::Answer {
                    id,
                    text,
                    allow: None,
                },
                Reply::Text(_) => Command::Message(follow_up),
                Reply::Private { key, label, value } => Command::Private {
                    id: if asked { id } else { String::new() },
                    key,
                    label,
                    value,
                },
            };
            self.send_agent_command(command, cx);
        }
        cx.notify();
        Some(Ok(said))
    }

    /// Leaves a question for a detail unanswered: a run that goes on does without it and leaves
    /// the field for the person.
    pub(super) fn skip_ask(&mut self, card: u64, cx: &mut Context<Self>) {
        let Some(ask) = self.sidebar.ask_mut(card) else {
            return;
        };
        ask.state = State::Skipped;
        let (run, id) = (ask.run, ask.question.id.clone());
        if run == self.sidebar.runs {
            // A run stopped for the person stays so until they say to go on.
            self.tell_agent(Command::Skip(id), cx);
        }
        cx.notify();
    }

    fn keep_privately(&mut self, card: u64, cx: &mut Context<Self>) {
        if let Some(ask) = self.sidebar.ask_mut(card) {
            ask.keep_private = !ask.keep_private;
            let (field, private) = (ask.field.clone(), ask.keep_private);
            field.update(cx, |field, cx| field.set_masked(private, cx));
            cx.notify();
        }
    }

    /// Keeps the answer offered with `title` and `text` as its card's Save does. Whether the chat
    /// on screen had a card for it.
    pub(super) fn keep_proposal(
        &mut self,
        title: &str,
        text: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((card, at)) = self.sidebar.offered(title, text) else {
            return false;
        };
        self.answer_proposal(card, at, true, cx);
        true
    }

    fn answer_proposal(&mut self, card: u64, at: usize, keep: bool, cx: &mut Context<Self>) {
        let Some((proposal, _)) = self.sidebar.proposal_mut(card, at) else {
            return;
        };
        let (title, text) = (proposal.title.clone(), proposal.text.clone());
        if keep {
            let Some(vault) = self.profile_vault(cx) else {
                return;
            };
            vault.update(cx, |vault, cx| {
                vault.change(cx, |store| store.add_answer(&title, &text));
            });
        }
        if let Some((_, keeping)) = self.sidebar.proposal_mut(card, at) {
            *keeping = if keep {
                Keeping::Saved
            } else {
                Keeping::Skipped
            };
        }
        cx.notify();
    }

    /// Keeps the Yes or No pressed under a question a run stopped on, and goes on with the task.
    pub(super) fn answer_fact(&mut self, card: u64, yes: bool, cx: &mut Context<Self>) {
        if self.sidebar.working() {
            return;
        }
        let Some(question) = self
            .sidebar
            .fact_mut(card)
            .map(|fact| fact.question.clone())
        else {
            return;
        };
        if self.sidebar.run.is_none() && !self.sidebar_is_free() {
            return;
        }
        let (saved, message) = match self.profile_vault(cx) {
            Some(vault) => {
                let fact = vault.update(cx, |vault, cx| {
                    vault.change(cx, |store| store.answer_fact(&question, yes))
                });
                (fact.saved, fact.message)
            }
            None => (String::new(), asks::fact_message(&question, yes)),
        };
        if let Some(fact) = self.sidebar.fact_mut(card) {
            fact.pressed = true;
            fact.saved = saved;
        }
        if self.sidebar.run.is_none() {
            self.go_on(message, cx);
        } else {
            self.sidebar.append(Entry::User(message.clone()));
            self.send_agent_command(Command::Message(message), cx);
        }
        cx.notify();
    }

    /// Goes on with a task whose run has ended, in the tab on screen.
    fn go_on(&mut self, task: String, cx: &mut Context<Self>) {
        if let Some(tab) = self.tabs.active().map(|tab| tab.id) {
            self.begin_agent_run(tab, task, cx);
        }
    }

    /// Whether the chat on screen can start on a task now.
    fn sidebar_is_free(&self) -> bool {
        !self.sidebar.has_run()
    }
}
