//! What a run's vault work leaves in the chat: a question for a detail of the person's, as a card
//! with a box of its own; the answers a run offers to keep; and the yes or no a run stopped on.
//! Nothing is kept unless the person says so.

mod cards;

pub(super) use cards::{card, kind, pill, question, remembered};

use gpui::{App, AppContext as _, Context, Entity};
use sid_harness::{
    learn::Proposal,
    mission::{AskId, AskKind, Intent, OfferId},
    run::Question,
};

use crate::{address_bar::AddressBar, locale::t, window::BrowserWindow};

use super::{Entry, Sidebar};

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
    /// The run that offered them, counted as `Ask::run` is.
    run: u64,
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
    AskKind::of(question).is_detail()
}

impl Sidebar {
    fn next_card(&mut self) -> u64 {
        self.cards += 1;
        self.cards
    }

    /// Puts the card of a question for a detail in the chat, once. The box of a new one, for the window to watch.
    pub(super) fn add_ask(
        &mut self,
        question: Question,
        cx: &mut App,
    ) -> Option<Entity<AddressBar>> {
        let run = self.runs;
        if self.transcript.iter().any(
            |entry| matches!(entry, Entry::Ask(ask) if ask.run == run && ask.question.id == question.id),
        ) {
            return None;
        }
        let placeholder = if question.options.is_empty() {
            t("Your answer")
        } else {
            t("Or type your answer")
        };
        let field = cx.new(|cx| AddressBar::with_placeholder(cx, "", placeholder));
        field.update(cx, |field, cx| field.set_masked(question.private, cx));
        let card = self.next_card();
        self.append(Entry::Ask(Box::new(Ask {
            card,
            run,
            keep_private: question.private,
            question,
            state: State::Open,
            waited: false,
            note: "",
            field: field.clone(),
        })));
        Some(field)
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
        let run = self.runs;
        self.append(Entry::Offer(Offer {
            card,
            run,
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

    /// What an answer on the open card `card` tells the run: the words of `option`, one of the answers it offers, or
    /// those typed in its box, as they are, and whether the person keeps them private.
    pub(super) fn ask_intent(
        &mut self,
        card: u64,
        option: Option<String>,
        cx: &App,
    ) -> Option<Intent> {
        let ask = self.ask_mut(card)?;
        let text = option.unwrap_or_else(|| ask.field.read(cx).text().to_owned());
        let leg = u32::try_from(ask.run).ok()?;
        Some(super::mission::detail_intent(
            leg,
            &ask.question.id,
            text,
            ask.keep_private,
        ))
    }

    fn fact_mut(&mut self, card: u64) -> Option<&mut Fact> {
        self.transcript.iter_mut().find_map(|entry| match entry {
            Entry::Fact(fact) if fact.card == card && !fact.pressed => Some(fact),
            _ => None,
        })
    }

    // What the mission's changes do to the cards of the chat on screen (`mission.rs`). A card is found by the
    // mission's id of its question or offer: the run that asked (`Ask::run`, the mission's leg) and its id.

    fn ask_card_mut(&mut self, id: &AskId) -> Option<&mut Ask> {
        let run = u64::from(id.leg);
        self.transcript.iter_mut().find_map(|entry| match entry {
            Entry::Ask(ask)
                if ask.run == run
                    && ask.question.id == id.id
                    && matches!(ask.state, State::Open) =>
            {
                Some(ask.as_mut())
            }
            _ => None,
        })
    }

    /// The question for a detail was answered: its card says what was kept.
    pub(super) fn ask_answered(&mut self, id: &AskId, card: &str) {
        if let Some(ask) = self.ask_card_mut(id) {
            ask.note = "";
            ask.state = State::Answered(card.to_owned());
        }
    }

    pub(super) fn ask_skipped(&mut self, id: &AskId) {
        if let Some(ask) = self.ask_card_mut(id) {
            ask.state = State::Skipped;
        }
    }

    /// What went wrong with the answer on the card, in words the locale knows.
    pub(super) fn ask_note(&mut self, id: &AskId, note: &'static str) {
        if let Some(ask) = self.ask_card_mut(id) {
            ask.note = note;
        }
    }

    /// The yes-or-no `question` was answered: its card says what was kept.
    pub(super) fn fact_pressed(&mut self, question: &str, saved: &str) {
        let card = self
            .transcript
            .iter_mut()
            .rev()
            .find_map(|entry| match entry {
                Entry::Fact(fact) if !fact.pressed && fact.question == question => Some(fact),
                _ => None,
            });
        if let Some(fact) = card {
            fact.pressed = true;
            fact.saved = saved.to_owned();
        }
    }

    /// An offered answer was kept, or turned down.
    pub(super) fn offer_kept(&mut self, id: &OfferId, kept: bool) {
        let run = u64::from(id.leg);
        let answer = self.transcript.iter_mut().find_map(|entry| match entry {
            Entry::Offer(offer) if offer.run == run => offer
                .answers
                .iter_mut()
                .find(|(proposal, keeping)| proposal.id == id.id && *keeping == Keeping::Open),
            _ => None,
        });
        if let Some((_, keeping)) = answer {
            *keeping = if kept {
                Keeping::Saved
            } else {
                Keeping::Skipped
            };
        }
    }

    /// The mission's id of the answer offered at place `at` of the card `card`, while it is open.
    fn offer_id(&self, card: u64, at: usize) -> Option<OfferId> {
        self.transcript.iter().find_map(|entry| match entry {
            Entry::Offer(offer) if offer.card == card => offer
                .answers
                .get(at)
                .filter(|(_, keeping)| *keeping == Keeping::Open)
                .and_then(|(proposal, _)| {
                    Some(OfferId {
                        leg: u32::try_from(offer.run).ok()?,
                        id: proposal.id.clone(),
                    })
                }),
            _ => None,
        })
    }
}

impl BrowserWindow {
    /// Answers a run's question for a detail, from its card: the vault keeps the answer under `Answers/`, where every
    /// later run finds it, and the run is told (`mission.rs`).
    fn answer_ask(&mut self, card: u64, option: Option<String>, cx: &mut Context<Self>) {
        let Some(intent) = self.sidebar.ask_intent(card, option, cx) else {
            return;
        };
        if self.sidebar.run.is_none() && !self.sidebar_is_free() {
            return;
        }
        self.act_on_mission(intent, cx);
    }

    /// Leaves a question for a detail unanswered: a run that goes on does without it and leaves the field for the
    /// person.
    pub(super) fn skip_ask(&mut self, card: u64, cx: &mut Context<Self>) {
        let Some(ask) = self.sidebar.ask_mut(card) else {
            return;
        };
        let Ok(leg) = u32::try_from(ask.run) else {
            return;
        };
        let ask = AskId {
            leg,
            id: ask.question.id.clone(),
        };
        self.act_on_mission(Intent::Skip { ask }, cx);
    }

    fn keep_privately(&mut self, card: u64, cx: &mut Context<Self>) {
        if let Some(ask) = self.sidebar.ask_mut(card) {
            ask.keep_private = !ask.keep_private;
            let (field, private) = (ask.field.clone(), ask.keep_private);
            field.update(cx, |field, cx| field.set_masked(private, cx));
            cx.notify();
        }
    }

    fn answer_proposal(&mut self, card: u64, at: usize, keep: bool, cx: &mut Context<Self>) {
        if let Some(offer) = self.sidebar.offer_id(card, at) {
            self.act_on_mission(Intent::Keep { offer, keep }, cx);
        }
    }

    /// Keeps the Yes or No pressed under a question a run stopped on, and goes on with the task.
    pub(super) fn answer_fact(&mut self, card: u64, yes: bool, cx: &mut Context<Self>) {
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
        self.act_on_mission(Intent::Fact { question, yes }, cx);
    }

    /// Whether the chat on screen can start on a task now.
    fn sidebar_is_free(&self) -> bool {
        !self.sidebar.has_run()
    }
}
