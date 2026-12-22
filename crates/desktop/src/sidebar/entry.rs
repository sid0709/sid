//! What a chat of the panel is made of: its record, one entry for each thing said or done, in the
//! order it came.

use super::{agent, ask, draft::Draft, timer};

#[derive(Clone)]
pub(super) enum Entry {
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
