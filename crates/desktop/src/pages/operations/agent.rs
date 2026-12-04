use browser_core::{AgentNote, AgentViewMode, AnswerDepth};

use super::{Field, toggle};
use crate::pages::PageSnapshot;

impl PageSnapshot {
    pub(super) fn change_agent(&mut self, action: &str, field: Field<'_>) -> bool {
        let value = field("value").trim();
        let preferences = &mut self.preferences;
        let agent = &mut preferences.agent;
        match action {
            "agent-model" | "agent-planner" | "agent-summarizer" | "agent-quick" | "agent-deep"
            | "agent-image" | "agent-check" | "agent-search" => {
                if value.len() > 150
                    || !value
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"-_./:@~".contains(&byte))
                {
                    return false;
                }
                let model = match action {
                    "agent-model" => &mut preferences.agent_model,
                    "agent-planner" => &mut agent.planner,
                    "agent-quick" => &mut agent.quick_model,
                    "agent-deep" => &mut agent.deep_model,
                    "agent-image" => &mut agent.image_model,
                    "agent-check" => &mut agent.check_model,
                    "agent-search" => &mut agent.search_model,
                    _ => &mut agent.summarizer,
                };
                *model = value.into();
            }
            "agent-depth" => {
                let Some((depth, _, _)) = AnswerDepth::OPTIONS
                    .into_iter()
                    .find(|(_, key, _)| *key == value)
                else {
                    return false;
                };
                agent.answer_depth = depth;
            }
            "agent-view-mode" => {
                let Some((mode, _, _)) = AgentViewMode::OPTIONS
                    .into_iter()
                    .find(|(_, key, _)| *key == value)
                else {
                    return false;
                };
                agent.view_mode = mode;
            }
            "agent-autonomy" => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                agent.decide_actions = enabled;
            }
            "agent-answer-language" => {
                agent.answer_language = if value.is_empty() {
                    String::new()
                } else {
                    let Some((code, _)) = browser_core::translation_language(value) else {
                        return false;
                    };
                    code.into()
                };
            }
            "agent-skill" => {
                let name = field("skill");
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                if sid_harness::skill::built_in(name).is_none()
                    && !agent.custom_skills.contains_key(name)
                {
                    return false;
                }
                if enabled {
                    agent.skills.insert(name.into());
                } else {
                    agent.skills.remove(name);
                }
            }
            "agent-share-vault" if !self.guest => {
                let Some(enabled) = toggle(value) else {
                    return false;
                };
                agent.share_vault = enabled;
            }
            "remove-custom-skill" => {
                agent.custom_skills.remove(value);
                agent.skills.remove(value);
            }
            "agent-note" if !self.guest => {
                let title = field("title").trim();
                if title.is_empty() || title.len() > 100 || value.is_empty() || value.len() > 700 {
                    return false;
                }
                if let Some(note) = agent.notes.iter_mut().find(|note| note.title == title) {
                    note.text = value.into();
                } else if agent.notes.len() < 20 {
                    agent.notes.push(AgentNote {
                        title: title.into(),
                        text: value.into(),
                    });
                } else {
                    return false;
                }
            }
            "agent-note-remove" if !self.guest => agent.notes.retain(|note| note.title != value),
            _ => return false,
        }
        true
    }
}
