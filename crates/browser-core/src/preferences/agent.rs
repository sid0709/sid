use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentPreferences {
    pub planner: String,
    pub summarizer: String,
    pub quick_model: String,
    pub deep_model: String,
    pub image_model: String,
    pub check_model: String,
    pub search_model: String,
    pub answer_depth: AnswerDepth,
    pub view_mode: AgentViewMode,
    pub decide_actions: bool,
    pub answer_language: String,
    pub skills: BTreeSet<String>,
    pub notes: Vec<AgentNote>,
    pub share_vault: bool,
    pub custom_skills: BTreeMap<String, String>,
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
        (Self::Hybrid, "hybrid", "Hybrid"),
        (Self::Dom, "dom", "Page map"),
        (Self::Image, "image", "Pictures"),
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
