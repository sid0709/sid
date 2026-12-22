//! A mission as the phones' screens draw it (docs/agent-core.md H4.2): the harness's snapshot
//! (`sid_harness::mission::MissionSnapshot`) in shapes Swift and Kotlin take, made here once for
//! both apps. Pictures are files and moments are milliseconds since 1970, as in the snapshot.

use sid_harness::{
    milestones::State,
    mission::{
        Ask, AskId, AskKind, AskState, DraftState, Ending, How, Line, MissionSnapshot, Offer,
        OfferId, OfferState, RunState, Source,
    },
    resource::{ResourceEvent, ResourceKind, ResourceStatus},
};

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

/// Mission `id` as the screens draw it.
pub(super) fn mission(id: &str, snapshot: &MissionSnapshot) -> MobileMission {
    MobileMission {
        id: id.to_owned(),
        seq: snapshot.seq,
        updated_ms: snapshot.updated_ms,
        title: snapshot.title.clone(),
        run: run_state(&snapshot.run),
        leg: snapshot.leg,
        lines: snapshot.lines.iter().map(line).collect(),
        status: snapshot.status.clone(),
        plan: snapshot
            .plan
            .iter()
            .flat_map(|plan| &plan.items)
            .map(|item| MobileMilestone {
                title: item.title.clone(),
                state: match item.state {
                    State::Waiting => MobileMilestoneState::Waiting,
                    State::Now => MobileMilestoneState::Now,
                    State::Done => MobileMilestoneState::Done,
                    State::Failed => MobileMilestoneState::Failed,
                },
            })
            .collect(),
        asks: snapshot.asks.iter().map(ask).collect(),
        offers: snapshot.offers.iter().map(offer).collect(),
        facts: snapshot
            .facts
            .iter()
            .map(|fact| MobileFact {
                question: fact.question.clone(),
                answered: fact.answered,
                saved: fact.saved.clone(),
            })
            .collect(),
        ended: snapshot.ended.as_ref().map(ending),
        started_at_ms: snapshot.started_at_ms,
        taken: snapshot.taken,
    }
}

fn run_state(run: &RunState) -> MobileRunState {
    match run {
        RunState::Idle => MobileRunState::Idle,
        RunState::Working => MobileRunState::Working,
        RunState::Awaiting { ask } => MobileRunState::Awaiting { ask: ask.into() },
        RunState::Handoff { message } => MobileRunState::Handoff {
            message: message.clone(),
        },
    }
}

fn line(line: &Line) -> MobileLine {
    match line {
        Line::Person { text } => MobileLine::Person { text: text.clone() },
        Line::Step { text } => MobileLine::Step { text: text.clone() },
        Line::Note { text, detail } => MobileLine::Note {
            text: text.clone(),
            detail: detail.clone(),
        },
        Line::Sid { text } => MobileLine::Sid { text: text.clone() },
        Line::Resource { event } => MobileLine::Resource {
            resource: resource(event),
        },
        Line::Draft { draft } => MobileLine::Draft {
            answer: draft.answer.clone(),
            url: draft.url.clone(),
            title: draft.title.clone(),
            state: match draft.state {
                DraftState::Writing => MobileDraftState::Writing,
                DraftState::Checking => MobileDraftState::Checking,
                DraftState::Confirmed => MobileDraftState::Confirmed,
                DraftState::Unconfirmed => MobileDraftState::Unconfirmed,
                DraftState::Stopped => MobileDraftState::Stopped,
            },
        },
        Line::Picture { path } => MobileLine::Picture {
            path: path.to_string_lossy().into_owned(),
        },
        Line::Ask { ask } => MobileLine::Ask { ask: ask.into() },
        Line::Offer { ids } => MobileLine::Offer {
            ids: ids.iter().map(Into::into).collect(),
        },
        Line::Fact { question } => MobileLine::Fact {
            question: question.clone(),
        },
        Line::Sources { sources } => MobileLine::Sources {
            sources: sources.iter().map(source).collect(),
        },
        Line::Took { millis, how } => MobileLine::Took {
            millis: *millis,
            how: how_of(*how),
        },
        // A file the run made, and the pieces it works on side by side: notes, as the iPhone has no
        // workspace and no tabs for them yet.
        Line::File { file } => MobileLine::Note {
            text: file.name.clone(),
            detail: file.note.clone(),
        },
        Line::Crew { crew } => MobileLine::Note {
            text: crew.title.clone(),
            detail: crew
                .pieces
                .iter()
                .map(|piece| match piece.said.as_str() {
                    "" => piece.title.clone(),
                    said => format!("{}: {said}", piece.title),
                })
                .collect::<Vec<_>>()
                .join("\n"),
        },
        // What the Memory Vault's writer changed: a note until the iPhone keeps a Memory Vault of its own.
        Line::Remembered { memories } => MobileLine::Note {
            text: "Memory".into(),
            detail: memories
                .iter()
                .map(|memory| memory.text.clone())
                .collect::<Vec<_>>()
                .join("\n"),
        },
    }
}

fn resource(event: &ResourceEvent) -> MobileResource {
    MobileResource {
        title: event.title.clone(),
        kind: match event.kind {
            ResourceKind::Skill => MobileResourceKind::Skill,
            ResourceKind::Memory => MobileResourceKind::Memory,
            ResourceKind::App => MobileResourceKind::App,
            ResourceKind::Mcp => MobileResourceKind::Mcp,
            ResourceKind::Plugin => MobileResourceKind::Plugin,
            // The iPhone keeps no Key Vault yet; a key's tool is a tool there.
            ResourceKind::Key => MobileResourceKind::Mcp,
        },
        status: match event.status {
            ResourceStatus::Opened => MobileResourceStatus::Opened,
            ResourceStatus::Started => MobileResourceStatus::Started,
            ResourceStatus::Succeeded => MobileResourceStatus::Succeeded,
            ResourceStatus::Failed => MobileResourceStatus::Failed,
        },
    }
}

fn source(source: &Source) -> MobileSource {
    MobileSource {
        label: source.label.clone(),
        url: source.url.clone(),
    }
}

fn how_of(how: How) -> MobileHow {
    match how {
        How::Done => MobileHow::Done,
        How::Failed => MobileHow::Failed,
        How::Stopped => MobileHow::Stopped,
    }
}

fn ending(ending: &Ending) -> MobileEnding {
    MobileEnding {
        how: how_of(ending.how),
        text: ending.text.clone(),
    }
}

fn ask(ask: &Ask) -> MobileAsk {
    MobileAsk {
        id: (&ask.id).into(),
        text: ask.question.text.clone(),
        options: ask
            .question
            .options
            .iter()
            .map(|choice| MobileChoice {
                label: choice.label.clone(),
                detail: choice.detail.clone(),
                recommended: choice.recommended,
            })
            .collect(),
        why: ask.question.why.clone(),
        kind: match &ask.kind {
            AskKind::Reply => MobileAskKind::Reply,
            AskKind::Permission => MobileAskKind::Permission,
            AskKind::ToolPermission => MobileAskKind::ToolPermission,
            AskKind::Private => MobileAskKind::Private,
            AskKind::Detail { about, private } => MobileAskKind::Detail {
                about: about.clone(),
                private: *private,
            },
        },
        state: match &ask.state {
            AskState::Open => MobileAskState::Open,
            AskState::Answered { card } => MobileAskState::Answered { card: card.clone() },
            AskState::Skipped => MobileAskState::Skipped,
            AskState::Closed => MobileAskState::Closed,
        },
        waited: ask.waited,
    }
}

fn offer(offer: &Offer) -> MobileOffer {
    MobileOffer {
        id: (&offer.id).into(),
        title: offer.proposal.title.clone(),
        text: offer.proposal.text.clone(),
        state: match offer.state {
            OfferState::Open => MobileOfferState::Open,
            OfferState::Kept => MobileOfferState::Kept,
            OfferState::Declined => MobileOfferState::Declined,
        },
    }
}
