use std::{path::Path, sync::atomic::AtomicBool};

use super::{Event, decisions::Checks, routing::Roles};

use browser_core::BrowserPreferences;
use sid_harness::{
    openrouter::OpenRouter,
    profile::Profile,
    run::{Agent, Config},
    skill::{Skill, built_in},
    task::Task,
};

use crate::sidebar::settings;

pub(super) struct RunOptions {
    drive: OpenRouter,
    planner: Option<OpenRouter>,
    summarizer: Option<OpenRouter>,
    skills: Vec<Skill>,
    profile: Profile,
    roles: Roles,
}

impl RunOptions {
    pub(super) fn new(
        path: &Path,
        preferences: &BrowserPreferences,
        store: Option<crate::private_data::Store>,
    ) -> Result<Self, String> {
        let agent = &preferences.agent;
        let provider = settings::provider_config(path)?;
        let optional = |name: &str| (!name.is_empty()).then(|| provider.model(name));
        let mut notes = Vec::new();
        if agent.share_vault {
            notes.extend(agent.notes.iter().cloned());
            if let Some(store) = store {
                notes.extend(store.notes()?);
            }
        }
        let notes = notes
            .iter()
            .map(|note| format!("{}\n{}", note.title, note.text))
            .collect::<Vec<_>>()
            .join("\n\n");
        Ok(Self {
            drive: provider.model(&preferences.agent_model),
            planner: optional(&agent.planner),
            summarizer: optional(&agent.summarizer),
            roles: Roles::new(provider, preferences),
            skills: agent
                .skills
                .iter()
                .filter_map(|name| {
                    built_in(name).or_else(|| Skill::parse(agent.custom_skills.get(name)?).ok())
                })
                .collect(),
            profile: Profile::new(notes),
        })
    }

    pub(super) fn prepare(
        &self,
        task: &mut Task,
        stop: &AtomicBool,
        emit: impl FnMut(Event),
    ) -> Result<Option<String>, String> {
        self.roles.prepare(task, &self.profile, stop, emit)
    }

    pub(super) fn configure(self, config: Config, task: &mut Task) -> (Agent, Profile) {
        task.skills = self.skills;
        let mut agent = Agent::new(config, Box::new(self.drive));
        if let Some(planner) = self.planner {
            agent = agent.with_planner(Box::new(planner));
        }
        if let Some(summarizer) = self.summarizer {
            agent = agent.with_summarizer(Box::new(summarizer));
        }
        if !self.roles.choices.check_model.is_empty() {
            agent = agent.with_decider(Box::new(Checks::new(
                self.roles.provider,
                self.roles.choices.check_model,
            )));
        }
        (agent, self.profile)
    }
}
