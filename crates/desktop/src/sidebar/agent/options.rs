use std::{path::Path, sync::atomic::AtomicBool};

use super::{Event, decisions::Checks, routing::Roles};

use browser_core::BrowserPreferences;
use sid_harness::{
    openrouter::OpenRouter,
    profile::Profile,
    run::{Agent, Config},
    skill::{Skill, built_in},
    task::Task,
    vault::{Answer, Vault},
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
        diary: &[browser_core::DiaryEntry],
        store: Option<&crate::private_data::Store>,
    ) -> Result<Self, String> {
        let agent = &preferences.agent;
        let provider = settings::provider_config(path)?;
        let optional = |name: &str| (!name.is_empty()).then(|| provider.model(name));
        let answers = if agent.share_vault {
            saved_answers(agent, diary, store)?
        } else {
            Vec::new()
        };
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
            profile: Profile::default().with_vault(Vault {
                answers,
                ..Vault::default()
            }),
        })
    }

    pub(super) fn prepare(
        &self,
        task: &mut Task,
        stop: &AtomicBool,
        mut emit: impl FnMut(Event),
    ) -> Result<super::routing::Prepared, String> {
        let prepared = self.roles.prepare(
            task,
            &self.profile,
            !self.skills.is_empty(),
            stop,
            &mut emit,
        )?;
        if matches!(prepared, super::routing::Prepared::Browser)
            && let Some(planner) = &self.planner
        {
            emit(Event::Progress("Planning the mission".into()));
            if let Ok(sheet) = sid_harness::intake::understand_in_language(
                planner,
                &task.goal,
                &self.profile,
                &task.site_notes,
                &task.conversation,
                &task.allowances,
                task.autonomy,
                &task.language,
            ) {
                task.milestones = sheet.milestones;
            }
        }
        Ok(prepared)
    }

    pub(super) fn configure(
        self,
        config: Config,
        task: &mut Task,
        selected: Option<OpenRouter>,
    ) -> (Agent, Profile) {
        task.skills = self.skills;
        let mut agent = Agent::new(config, Box::new(selected.unwrap_or(self.drive)));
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

fn saved_answers(
    agent: &browser_core::AgentPreferences,
    diary: &[browser_core::DiaryEntry],
    store: Option<&crate::private_data::Store>,
) -> Result<Vec<Answer>, String> {
    let mut answers = agent
        .notes
        .iter()
        .enumerate()
        .map(|(index, note)| Answer {
            id: format!("legacy-note-{index}"),
            title: note.title.clone(),
            text: note.text.clone(),
        })
        .collect::<Vec<_>>();
    if let Some(store) = store {
        answers.extend(store.notes()?.into_iter().map(|(id, note)| Answer {
            id: format!("note-{id}"),
            title: note.title,
            text: note.text,
        }));
    }
    if !diary.is_empty() {
        let text = diary
            .iter()
            .rev()
            .take(30)
            .map(|entry| {
                let mode = if entry.full_agent {
                    "Full Agent"
                } else {
                    "Agent Panel"
                };
                let outcome = match entry.outcome {
                    browser_core::RunOutcome::Completed => "completed",
                    browser_core::RunOutcome::Failed => "failed",
                    browser_core::RunOutcome::Stopped => "stopped",
                };
                format!(
                    "{} {} · {mode} · {outcome} · {}s",
                    entry.day, entry.time, entry.elapsed_seconds
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        answers.push(Answer {
            id: "diary".into(),
            title: "Recent Sid diary entries".into(),
            text,
        });
    }
    Ok(answers)
}
