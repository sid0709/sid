use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentPreferences {
    pub planner: String,
    pub summarizer: String,
    pub skills: BTreeSet<String>,
    pub notes: Vec<AgentNote>,
    pub share_vault: bool,
    pub custom_skills: BTreeMap<String, String>,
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
