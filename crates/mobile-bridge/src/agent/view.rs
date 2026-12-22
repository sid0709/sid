//! A mission as the phones' screens draw it (docs/agent-core.md H4.2): the harness's snapshot
//! (`sid_harness::mission::MissionSnapshot`) in shapes Swift and Kotlin take, made here once for
//! both apps. Pictures are files and moments are milliseconds since 1970, as in the snapshot.

mod drawn;

pub(super) use drawn::mission;

use sid_harness::mission::{AskId, OfferId};

/// A question of a mission: questions are numbered anew by each run (`leg`).
#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Record)]
pub struct MobileAskId {
    pub leg: u32,
    pub id: String,
}

/// An answer a run offered to keep, numbered like questions.
#[derive(Clone, Debug, PartialEq, Eq, Hash, uniffi::Record)]
pub struct MobileOfferId {
    pub leg: u32,
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileMission {
    pub id: String,
    /// The last change applied.
    pub seq: u64,
    pub updated_ms: u64,
    /// The first request in one line.
    pub title: String,
    pub run: MobileRunState,
    /// The runs begun so far.
    pub leg: u32,
    pub lines: Vec<MobileLine>,
    /// What holds the run up, in the person's language.
    pub status: Option<String>,
    pub plan: Vec<MobileMilestone>,
    pub asks: Vec<MobileAsk>,
    pub offers: Vec<MobileOffer>,
    pub facts: Vec<MobileFact>,
    /// How the last run ended; none while one goes on, or before the first.
    pub ended: Option<MobileEnding>,
    /// When the run going on began.
    pub started_at_ms: Option<u64>,
    /// The person holds the run's tab, and the run waits until they give it back.
    pub taken: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileRunState {
    Idle,
    Working,
    /// The run waits for the answer to this question.
    Awaiting {
        ask: MobileAskId,
    },
    /// The run stopped for the person to act on the page.
    Handoff {
        message: String,
    },
}

/// One line of a mission, in the order things happened.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileLine {
    Person {
        text: String,
    },
    Step {
        text: String,
    },
    Note {
        text: String,
        detail: String,
    },
    /// What Sid said: an answer, why it stopped, what it needs.
    Sid {
        text: String,
    },
    Resource {
        resource: MobileResource,
    },
    Draft {
        answer: String,
        url: String,
        title: String,
        state: MobileDraftState,
    },
    Picture {
        path: String,
    },
    /// Where a question was asked; its card is in `asks`.
    Ask {
        ask: MobileAskId,
    },
    /// Where answers were offered to keep; each is in `offers`.
    Offer {
        ids: Vec<MobileOfferId>,
    },
    /// Where a yes-or-no question was asked; it is in `facts`.
    Fact {
        question: String,
    },
    Sources {
        sources: Vec<MobileSource>,
    },
    /// How long the run took, and how it ended.
    Took {
        millis: u64,
        how: MobileHow,
    },
}

/// A skill, tool or memory a run used.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileResource {
    pub title: String,
    pub kind: MobileResourceKind,
    pub status: MobileResourceStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileResourceKind {
    Skill,
    Memory,
    App,
    Mcp,
    Plugin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileResourceStatus {
    Opened,
    Started,
    Succeeded,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileDraftState {
    Writing,
    Checking,
    Confirmed,
    Unconfirmed,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileSource {
    pub label: String,
    pub url: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileHow {
    Done,
    Failed,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileEnding {
    pub how: MobileHow,
    pub text: String,
}

/// A step of the run's plan.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileMilestone {
    pub title: String,
    pub state: MobileMilestoneState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileMilestoneState {
    Waiting,
    Now,
    Done,
    Failed,
}

/// A question the run asked, and what became of it.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileAsk {
    pub id: MobileAskId,
    pub text: String,
    /// The answers it offers, beside the person's own words: a page's list for a detail, or the run's own few for a
    /// choice, one of them recommended.
    pub options: Vec<MobileChoice>,
    /// Why the run asks, or why it recommends the answer it does; empty when it says nothing.
    pub why: String,
    pub kind: MobileAskKind,
    pub state: MobileAskState,
    /// The run waited for this answer, with nothing else left to do.
    pub waited: bool,
}

/// One answer a question offers.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileChoice {
    pub label: String,
    /// A line on what it means; empty when there is none.
    pub detail: String,
    /// The answer the run would give, and goes on with until the person answers. At most one is.
    pub recommended: bool,
}

/// What a question asks for, which says how it is answered.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileAskKind {
    /// Words, or one of the options.
    Reply,
    /// Leave for an action that cannot be taken back: allowed or not.
    Permission,
    /// Leave for a connected tool's call: allowed or not.
    ToolPermission,
    /// Something private with no name in the vault: the person enters it on the page.
    Private,
    /// A detail of the person's, by what the vault calls it.
    Detail { about: String, private: bool },
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileAskState {
    Open,
    /// Answered; `card` is what the question's card says of the answer.
    Answered {
        card: String,
    },
    Skipped,
    Closed,
}

/// An answer the run typed that the vault does not have.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileOffer {
    pub id: MobileOfferId,
    pub title: String,
    pub text: String,
    pub state: MobileOfferState,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum MobileOfferState {
    Open,
    Kept,
    Declined,
}

/// A yes-or-no question about the person that a run stopped on.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct MobileFact {
    pub question: String,
    pub answered: Option<bool>,
    /// What the vault kept of the answer.
    pub saved: String,
}

impl From<&AskId> for MobileAskId {
    fn from(id: &AskId) -> Self {
        Self {
            leg: id.leg,
            id: id.id.clone(),
        }
    }
}

impl From<&MobileAskId> for AskId {
    fn from(id: &MobileAskId) -> Self {
        Self {
            leg: id.leg,
            id: id.id.clone(),
        }
    }
}

impl From<&OfferId> for MobileOfferId {
    fn from(id: &OfferId) -> Self {
        Self {
            leg: id.leg,
            id: id.id.clone(),
        }
    }
}

impl From<&MobileOfferId> for OfferId {
    fn from(id: &MobileOfferId) -> Self {
        Self {
            leg: id.leg,
            id: id.id.clone(),
        }
    }
}
