use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// The agent's settings a person keeps in their profile. Its models and how it runs are the
/// whole app's (`AgentSettings`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentPreferences {
    pub answer_language: String,
    pub skills: BTreeSet<String>,
    pub notes: Vec<AgentNote>,
    pub share_vault: bool,
    pub custom_skills: BTreeMap<String, String>,
    /// Prompts the agent runs by itself at a time, on the sites they name. Run state (what each
    /// has handled, the history, what waits for a yes) is in a file of its own.
    #[serde(deserialize_with = "crate::schedule::lenient")]
    pub schedules: Vec<crate::Schedule>,
    /// Steps recorded on a page, to be replayed or turned into a prompt.
    #[serde(deserialize_with = "crate::routine::lenient_routines")]
    pub routines: Vec<crate::Routine>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnswerDepth {
    #[default]
    Auto,
    Quick,
    Deep,
}

impl AnswerDepth {
    pub const OPTIONS: [(Self, &'static str, &'static str); 3] = [
        (Self::Auto, "auto", "Auto"),
        (Self::Quick, "quick", "Quick"),
        (Self::Deep, "deep", "Deep"),
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentViewMode {
    #[default]
    Hybrid,
    Dom,
    Image,
}

impl AgentViewMode {
    pub const OPTIONS: [(Self, &'static str, &'static str); 3] = [
        (Self::Image, "image", "Screen"),
        (Self::Dom, "dom", "Page"),
        (Self::Hybrid, "hybrid", "Both"),
    ];
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentNote {
    pub title: String,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunOutcome {
    Completed,
    Failed,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiaryEntry {
    pub day: String,
    pub time: String,
    pub outcome: RunOutcome,
    pub elapsed_seconds: u64,
    pub full_agent: bool,
}
