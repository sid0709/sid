//! What a chat of the panel is made of: its record, one entry for each thing said or done, in the
//! order it came.

use serde::{Deserialize, Serialize};
use sid_harness::{
    mission::{Crew, MadeFile, board::Stage},
    resource::{ResourceKind, ResourceStatus},
};

use super::{
    agent::{self, Event, Told},
    ask,
    draft::Draft,
    timer,
};
use crate::locale::t;

#[cfg(test)]
pub(super) mod tests;

#[derive(Clone)]
pub(super) enum Entry {
    User(String),
    /// A line of what is happening, in the window's own words.
    Activity(String),
    /// A line a run told, with what it was (docs/agent-sidebar.md). Whoever reads the record takes
    /// its words as those of an `Activity`.
    Worked {
        text: String,
        kind: Work,
    },
    /// A line of what a run is doing, with more under it.
    Note {
        text: String,
        detail: String,
    },
    Reply(String),
    /// The answer a web search drafted, and how checking it on its page went.
    Draft(Draft),
    Picture(agent::Picture),
    /// The files the person handed over with what they say in the entry after it. `alone`: with no words of their own, so
    /// that what they say is only the names of the files.
    Given {
        files: Vec<MadeFile>,
        alone: bool,
    },
    /// A file a run made, as it is now.
    File(MadeFile),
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
    /// The pieces of a run's task that are worked on side by side, and whether the person opened the whole list.
    Crew {
        crew: Crew,
        open: bool,
    },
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
        /// The stages of its run's plan as they stood at the end; none for a run without one.
        stages: Vec<Stage>,
    },
}

impl Entry {
    /// The words of a line of what is happening, whoever told it.
    pub(super) fn line(&self) -> Option<&str> {
        match self {
            Self::Activity(text) | Self::Worked { text, .. } => Some(text),
            _ => None,
        }
    }

    /// Whether the chat goes to its end to show it: what the person said, is told or is asked. What a
    /// run tells of its work moves nobody who reads something further up.
    pub(super) fn is_for_the_person(&self) -> bool {
        !matches!(
            self,
            Self::Worked { .. }
                | Self::Note { .. }
                | Self::File(_)
                | Self::Crew { .. }
                | Self::Remembered(_)
        )
    }
}

/// What a line that a run told was.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Work {
    /// The window's own first lines of a run, before the run says anything.
    Start,
    /// What the run says it does, in its own words.
    Said,
    /// What it did on the page, in the words of the tool.
    Did,
    /// Where it is, in words that are the same in every run.
    State,
    /// What it used: a skill, something of the vaults, an app or a tool.
    Used {
        resource: ResourceKind,
        title: String,
        status: ResourceStatus,
    },
}

/// The lines of a run's progress that are the same in every run. The harness takes its words from
/// the app's own table (`sid_harness::words`), so they are those of `t`.
pub(super) const STATES: [&str; 3] = [
    "Waiting for the page to load",
    "Writing a reply",
    "Drawing the picture",
];

impl Work {
    /// What the line of a run's event is, for an event that leaves one: the change it makes says
    /// the words alone.
    pub(super) fn of(event: &Event) -> Option<Self> {
        match event {
            Event::Told(Told::Progress(text)) => {
                let same = STATES.iter().any(|state| t(state) == text);
                Some(if same { Self::State } else { Self::Said })
            }
            Event::Told(Told::Action(_)) => Some(Self::Did),
            _ => None,
        }
    }
}
