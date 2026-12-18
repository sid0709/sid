//! What the phones' screens send a mission when the person does something (docs/agent-core.md
//! H4.2), and what it came to. A screen never decides what an answer means: it says where the
//! person's words came from, and the harness decides the rest as on every platform
//! (`sid_harness::mission::intend`).

use sid_harness::mission::{AskAnswer, Effects, Intent, Refusal};

use super::view::{MobileAskId, MobileOfferId};

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileIntent {
    /// What the person typed in the composer, not in a question's own field.
    Type {
        text: String,
    },
    /// An answer given on a question's own card or field.
    Answer {
        ask: MobileAskId,
        answer: MobileAnswer,
    },
    /// The person will not answer this question for a detail.
    Skip {
        ask: MobileAskId,
    },
    /// The Yes or No of a question the run stopped on.
    Fact {
        question: String,
        yes: bool,
    },
    /// Keep an offered answer, or not.
    Keep {
        offer: MobileOfferId,
        keep: bool,
    },
    /// The person is done on the page: the run goes on.
    Continue,
    Stop,
    /// The person takes the run's tab over: the run waits until they give it back.
    TakeOver,
    /// The person gives the tab back to the run.
    GiveBack,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileAnswer {
    /// One of the question's options, or words for a plain question.
    Text { text: String },
    /// Allowed or not, for a question that needs a decision; `said` is the button's words.
    Decision { allow: bool, said: String },
    /// A detail of the person's.
    Detail { text: String, private: bool },
}

/// Why an intent was not carried out. Each screen says it in its own words.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileRefusal {
    /// Words typed in the composer do not answer a question that needs a decision: its buttons do.
    UseDecision,
    /// A private value with no name in the vault is entered on the page, and then the person
    /// continues.
    EnterOnPage,
    /// The question, the yes-or-no or the offer is no longer open, or takes no such answer.
    NotOpen,
    /// A yes-or-no is answered while the run waits for the person, not while it works.
    Busy,
    /// The answer could not be kept, and why.
    Vault { note: String },
}

/// What an intent came to.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileSent {
    /// A run began on the request.
    pub began: bool,
    /// The run going on was stopped.
    pub stopped: bool,
    pub refused: Option<MobileRefusal>,
}

impl From<MobileIntent> for Intent {
    fn from(intent: MobileIntent) -> Self {
        match intent {
            MobileIntent::Type { text } => Intent::Type { text },
            MobileIntent::Answer { ask, answer } => Intent::Answer {
                ask: (&ask).into(),
                answer: match answer {
                    MobileAnswer::Text { text } => AskAnswer::Text { text },
                    MobileAnswer::Decision { allow, said } => AskAnswer::Decision { allow, said },
                    MobileAnswer::Detail { text, private } => AskAnswer::Detail { text, private },
                },
            },
            MobileIntent::Skip { ask } => Intent::Skip { ask: (&ask).into() },
            MobileIntent::Fact { question, yes } => Intent::Fact { question, yes },
            MobileIntent::Keep { offer, keep } => Intent::Keep {
                offer: (&offer).into(),
                keep,
            },
            MobileIntent::Continue => Intent::Continue,
            MobileIntent::Stop => Intent::Stop,
            MobileIntent::TakeOver => Intent::TakeOver,
            MobileIntent::GiveBack => Intent::GiveBack,
        }
    }
}

impl From<&Effects> for MobileSent {
    fn from(effects: &Effects) -> Self {
        Self {
            began: effects.begin.is_some(),
            stopped: effects.stop,
            refused: effects.refused.as_ref().map(|refusal| match refusal {
                Refusal::UseDecision => MobileRefusal::UseDecision,
                Refusal::EnterOnPage => MobileRefusal::EnterOnPage,
                Refusal::NotOpen => MobileRefusal::NotOpen,
                Refusal::Busy => MobileRefusal::Busy,
                Refusal::Vault { note } => MobileRefusal::Vault { note: note.clone() },
            }),
        }
    }
}
