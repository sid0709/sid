use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

/// The agent's settings a person keeps in their profile. Its models and how it runs are the
/// whole app's (`AgentSettings`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentPreferences {
    pub answer_language: String,
    /// The skills the person turned on.
    pub skills: BTreeSet<String>,
    /// The skills that are on until turned off (the ones that work with the person's signed-in session) which the
    /// person turned off.
    pub skills_off: BTreeSet<String>,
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

impl AgentPreferences {
    /// Whether a skill is on: the person turned it on, or it is on until turned off (`on_by_default`)
    /// and they did not turn it off.
    pub fn skill_on(&self, name: &str, on_by_default: bool) -> bool {
        self.skills.contains(name) || (on_by_default && !self.skills_off.contains(name))
    }

    /// Turns a skill on or off. One that is on until turned off is kept off by its name.
    pub fn set_skill(&mut self, name: &str, on: bool, on_by_default: bool) {
        if on {
            self.skills_off.remove(name);
            if !on_by_default {
                self.skills.insert(name.into());
            }
        } else {
            self.skills.remove(name);
            if on_by_default {
                self.skills_off.insert(name.into());
            }
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skill_on_until_turned_off_is_on_and_stays_off_once_turned_off() {
        let mut agent = AgentPreferences::default();
        assert!(agent.skill_on("gmail", true) && !agent.skill_on("pdf", false));
        agent.set_skill("gmail", false, true);
        agent.set_skill("pdf", true, false);
        assert!(!agent.skill_on("gmail", true) && agent.skill_on("pdf", false));
        assert_eq!((agent.skills_off.len(), agent.skills.len()), (1, 1));
        agent.set_skill("gmail", true, true);
        agent.set_skill("pdf", false, false);
        assert!(agent.skill_on("gmail", true) && !agent.skill_on("pdf", false));
        assert!(agent.skills_off.is_empty() && agent.skills.is_empty());
    }

    #[test]
    fn a_profile_kept_before_has_no_skill_turned_off() {
        let kept: AgentPreferences = serde_json::from_str(r#"{"answer_language":"ko","skills":["pdf"]}"#).unwrap();
        assert!(kept.skills_off.is_empty() && kept.skill_on("gmail", true) && kept.skill_on("pdf", false));
    }
}
