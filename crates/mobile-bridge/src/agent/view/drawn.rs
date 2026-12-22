//! A mission's snapshot turned into the shapes the phones take.

use sid_harness::{
    milestones::State,
    mission::{
        Ask, AskKind, AskState, DraftState, Ending, How, Line, MissionSnapshot, Offer, OfferState,
        RunState, Source,
    },
    resource::{ResourceEvent, ResourceKind, ResourceStatus},
};

use super::*;

/// Mission `id` as the screens draw it.
pub(in crate::agent) fn mission(id: &str, snapshot: &MissionSnapshot) -> MobileMission {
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
        // A file the run made, files the person handed over, and the pieces it works on side by side:
        // notes, as the iPhone has no workspace and no tabs for them yet.
        Line::File { file } => MobileLine::Note {
            text: file.name.clone(),
            detail: file.note.clone(),
        },
        Line::Given { files, .. } => MobileLine::Note {
            text: files
                .iter()
                .map(|file| file.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
            detail: String::new(),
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
