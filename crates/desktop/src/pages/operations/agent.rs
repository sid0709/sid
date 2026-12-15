use browser_core::AgentNote;

use super::{Field, toggle};
use crate::pages::PageSnapshot;

impl PageSnapshot {
    /// The profile's switch for every AI feature.
    pub(super) fn change_ai(&mut self, action: &str, value: &str) -> bool {
        let Some(enabled) = toggle(value).filter(|_| action == "ai-features" && !self.guest) else {
            return false;
        };
        self.preferences.ai_off = !enabled;
        true
    }

    pub(super) fn change_agent(&mut self, action: &str, field: Field<'_>) -> bool {
        let value = field("value").trim();
        let preferences = &mut self.preferences;
        let agent = &mut preferences.agent;
        match action {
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
                let by_default = sid_harness::skill::built_in(name).is_some()
                    && crate::sidebar::agent::on_by_default(name);
                agent.set_skill(name, enabled, by_default);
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
