//! What a run is given: the person's choices in Settings > You and the Agent, what their profile
//! lets Sid use, and the models those choices name. The options are the harness's
//! (`sid_harness::conduct::options`, docs/agent-core.md H2.4.3): the app reads its settings into
//! them, and makes the run's clients on the person's provider (`ProviderClients`): a key's, a server
//! of their own, or a plan's program.

use std::{sync::Arc, time::Duration};

use browser_core::{AgentSettings, AgentViewMode, AnswerDepth, BrowserPreferences, model_id};
use memory_vault::RunVault;
use sid_harness::{
    conduct::options::{Clients, DEFAULT_FACTS, Depth, Models, THINKING},
    mission::picture::Drawer,
    openrouter::OpenRouter,
    ports::{Decider, Model},
    profile::Profile,
    skill::{Skill, built_in, built_in_names},
    spoken::{SERVER_CHECK_LIMIT, SERVER_ROUTE_LIMIT, Spoken},
    task::Mode,
};

pub(crate) use sid_harness::conduct::options::{Limits, RunOptions, Unattended};

use crate::agent_settings::{AgentHub, KeyProvider, ProviderConfig, subscription::CliDecider};

use super::decisions::Decisions;

/// Only session skills start enabled. Each human verification skill needs its own opt-in.
pub(crate) fn on_by_default(name: &str) -> bool {
    sid_harness::skillset::by_name(name).is_some()
}

/// The built-in skills that are on (turned on, or on until turned off), by name: what the harness's
/// Connected Apps and the Today rail's calendars weigh (`sid_harness::connect`).
pub(crate) fn skills_on(preferences: &BrowserPreferences) -> Vec<String> {
    built_in_names()
        .filter(|name| preferences.agent.skill_on(name, on_by_default(name)))
        .map(str::to_owned)
        .collect()
}

/// The skills a run is given: the built-in ones that are on (turned on, or on until turned off), then
/// the ones the person imported and turned on.
pub(super) fn enabled_skills(preferences: &BrowserPreferences) -> impl Iterator<Item = Skill> {
    let agent = &preferences.agent;
    let built_ins = built_in_names()
        .filter(|name| agent.skill_on(name, on_by_default(name)))
        .filter_map(built_in);
    let imported = agent
        .skills
        .iter()
        .filter(|name| built_in(name).is_none())
        .filter_map(|name| Skill::parse(agent.custom_skills.get(name)?).ok());
    built_ins.chain(imported)
}

/// The run's options, read from the person's settings, with the vault the run was handed.
pub(super) fn run_options(
    provider: ProviderConfig,
    settings: AgentSettings,
    preferences: &BrowserPreferences,
    vault: &RunVault,
) -> RunOptions {
    let agent = &preferences.agent;
    let facts = if vault.vault.is_empty() {
        DEFAULT_FACTS
    } else {
        ""
    };
    RunOptions {
        models: models(&settings),
        read_only: settings.read_only,
        decides: settings.decides,
        steps: settings.steps,
        mode: match settings.view {
            AgentViewMode::Hybrid => Mode::Hybrid,
            AgentViewMode::Dom => Mode::Dom,
            AgentViewMode::Image => Mode::Image,
        },
        language: browser_core::translation_language(&agent.answer_language)
            .map(|(_, name)| name.to_owned())
            .unwrap_or_default(),
        download_folder: preferences
            .downloads
            .directory
            .clone()
            .or_else(dirs::download_dir),
        profile: Profile::new(facts).with_vault(vault.vault.clone()),
        resources: vault.resources.clone(),
        skills: enabled_skills(preferences).collect(),
        unattended: None,
        clients: Arc::new(ProviderClients {
            provider: provider.for_run(),
            effort: settings.effort.clone(),
            thinks: settings.thinking,
        }),
        // The profile's folder, and its Key Vault's store, are the run's kit's (`agent::job`).
        keeping: None,
        key_values: None,
    }
}

/// The run's profile folder, where the harness reads the person's memories and keys and keeps what lasts, and the
/// system's store a key sent in a request is read from: the kit's, none in a window that keeps nothing.
pub(super) fn keep_in(options: &mut RunOptions, kit: &crate::vault::Kit) {
    options.keeping = kit.keeping.clone();
    options.key_values = kit.keeping.as_deref().map(|folder| {
        Arc::new(crate::vault::KeyCredentials::for_runs(folder)) as Arc<dyn sid_harness::keys::KeyValues>
    });
}

/// The clients of the person's provider and the models they chose, for the harness's keeper of their diary and Memory
/// Vault (`sid_harness::mission::Keeper`), which picks the model it writes with.
pub(crate) fn keeping_clients(hub: &AgentHub) -> Result<(Arc<dyn Clients>, Models), String> {
    let settings = hub.settings();
    let clients = ProviderClients {
        provider: hub.provider()?.for_run(),
        effort: settings.effort.clone(),
        thinks: settings.thinking,
    };
    Ok((Arc::new(clients), models(&settings)))
}

/// The models of each role the settings name: none where they name none.
fn models(settings: &AgentSettings) -> Models {
    let chosen = |value: &str| model_id(value).map(str::to_owned);
    Models {
        driving: settings.driving_model().to_owned(),
        captcha: Some(settings.captcha_model().to_owned()),
        planning: chosen(&settings.planning),
        summary: chosen(&settings.summary),
        quick: chosen(&settings.quick),
        deep: chosen(&settings.deep),
        depth: match settings.depth {
            AnswerDepth::Auto => Depth::Auto,
            AnswerDepth::Quick => Depth::Quick,
            AnswerDepth::Deep => Depth::Deep,
        },
        image: chosen(&settings.image),
        search: chosen(&settings.search),
        // A server of the person's own has no provider's decision model: with none named, its
        // driving model decides.
        decider: if !settings.local_server.trim().is_empty() && settings.decider.trim().is_empty() {
            settings.driving_model().to_owned()
        } else {
            settings.decider.clone()
        },
    }
}

/// The run's clients on the person's provider: a key's, a server of their own, or a plan's
/// program.
pub(super) struct ProviderClients {
    provider: ProviderConfig,
    /// How much a plan's driving model thinks, as the person chose it in Settings.
    effort: String,
    /// Whether a key's driving model thinks before each step, as the person chose it in Settings.
    thinks: bool,
}

impl ProviderClients {
    /// How much a key's driving model is asked to think: not at all, unless the person turned its thinking on; then as much
    /// as the harness says (`THINKING`). A server of the person's own is asked for none, since what it takes is not known.
    fn key_effort(&self) -> &'static str {
        if self.thinks && !self.provider.own_server() {
            THINKING
        } else {
            "none"
        }
    }
}

impl Clients for ProviderClients {
    fn client(&self, model: &str) -> Box<dyn Model + Send + Sync> {
        Box::new(self.provider.model(model))
    }

    /// The model that drives the page. On a plan it thinks as much as the person chose in Settings (the efforts that
    /// plan's program takes); on a key it goes by `key_effort`, since the efforts of a plan's program are not a key's.
    fn driver(&self, model: &str) -> Box<dyn Model + Send + Sync> {
        match self.provider.subscription() {
            Some(plan) => Box::new(self.provider.engine(
                model,
                plan.effort_or_least(&self.effort),
                None,
            )),
            None => match self.key_effort() {
                "none" => self.client(model),
                effort => self.thinking(model, effort),
            },
        }
    }

    fn summarizer(&self, model: &str, timeout: Duration) -> Box<dyn Model + Send + Sync> {
        Box::new(self.provider.engine(model, "none", Some(timeout)))
    }

    fn keyed(&self, model: &str, effort: &str) -> OpenRouter {
        self.provider.client(model, effort)
    }

    fn openrouter(&self) -> bool {
        self.provider.provider == KeyProvider::OpenRouter
    }

    fn decisions(&self, model: &str) -> Decisions {
        let keyed = self.provider.keyed().unwrap_or(&self.provider);
        Decisions::new(
            keyed.provider == KeyProvider::OpenRouter,
            keyed.bearer(),
            model,
        )
    }

    /// The decision model that checks the screen. A plan runs the models that drive and answer, and the key kept beside
    /// it, when there is one, does the checks: a second each and one at every step, where a plan's program is started
    /// for each call and takes seconds. With no key beside the plan, the plan's program does them.
    fn decider(&self, model: &str) -> Box<dyn Decider + Send + Sync> {
        match self.provider.subscription() {
            Some(plan) if self.provider.keyed().is_none() => Box::new(CliDecider::new(plan, model)),
            // A server of the person's own has no Decisions API, and every call goes to it: its
            // chat model is asked in words.
            _ if self.provider.own_server() => Box::new(Spoken::new(Box::new(
                self.provider
                    .engine(model, "none", Some(SERVER_CHECK_LIMIT)),
            ))),
            _ => Box::new(self.decisions(model)),
        }
    }

    fn router(&self, model: &str) -> Box<dyn Decider + Send + Sync> {
        match self.provider.subscription() {
            Some(plan) if self.provider.keyed().is_none() => {
                Box::new(CliDecider::routing(plan, model))
            }
            _ if self.provider.own_server() => Box::new(Spoken::new(Box::new(
                self.provider
                    .engine(model, "none", Some(SERVER_ROUTE_LIMIT)),
            ))),
            _ => Box::new(self.decisions(model).routing()),
        }
    }

    fn drawer(&self) -> Result<Drawer, String> {
        let provider = drawing_provider(&self.provider)?;
        Ok(Drawer {
            endpoint: provider.endpoint().to_owned(),
            openai: provider.provider == KeyProvider::OpenAi,
            bearer: provider.bearer(),
        })
    }
}

/// Who draws: the provider itself, or, while the agent runs on a plan, the key the person keeps
/// beside it (the Settings page offers any picture model for that reason). A plan alone draws none.
fn drawing_provider(provider: &ProviderConfig) -> Result<&ProviderConfig, String> {
    match provider.subscription() {
        None => Ok(provider),
        Some(_) => provider.keyed().ok_or_else(|| {
            "A plan draws no pictures. Pictures need an OpenRouter or OpenAI key, or a model server of your own."
                .into()
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agent_settings::{Subscription, model_key};
    use sid_harness::ports::Model;

    fn options(provider: ProviderConfig, settings: AgentSettings) -> RunOptions {
        run_options(
            provider,
            settings,
            &BrowserPreferences::default(),
            &RunVault::default(),
        )
    }

    #[test]
    fn the_session_skills_are_on_until_turned_off_and_text_skills_can_be_enabled() {
        let names = |preferences: &BrowserPreferences| -> Vec<String> {
            enabled_skills(preferences).map(|skill| skill.name).collect()
        };
        let mut preferences = BrowserPreferences::default();
        let given = names(&preferences);
        for session in ["gmail", "google-accounts", "notion", "slack", "x-twitter", "youtube"] {
            assert!(given.iter().any(|name| name == session), "{session}: {given:?}");
        }
        assert!(!given.iter().any(|name| name == "pdf"), "a text skill waits to be turned on");
        preferences.agent.set_skill("gmail", false, on_by_default("gmail"));
        preferences.agent.set_skill("pdf", true, on_by_default("pdf"));
        let given = names(&preferences);
        assert!(!given.iter().any(|name| name == "gmail") && given.iter().any(|name| name == "pdf"), "{given:?}");
    }

    #[test]
    fn human_verification_watchers_follow_the_individual_switches() {
        use sid_harness::skill::{CAPTCHA, HCAPTCHA, TURNSTILE};
        let enabled = |prefs: &BrowserPreferences, key: &str| {
            enabled_skills(prefs).any(|skill| skill.name == key)
        };
        let mut prefs = BrowserPreferences::default();
        let handlers = [CAPTCHA, HCAPTCHA, TURNSTILE];
        assert!(handlers.iter().all(|key| !enabled(&prefs, key)));
        for selected in handlers {
            for on in [true, false] {
                prefs.agent.set_skill(selected, on, on_by_default(selected));
                let names = skills_on(&prefs);
                for key in handlers {
                    let expected = on && key == selected;
                    assert_eq!(enabled(&prefs, key), expected, "{key}");
                    assert_eq!(names.iter().any(|name| name == key), expected, "{key}");
                }
            }
        }
    }

    #[test]
    fn a_chat_task_is_told_the_fastest_way_and_not_the_route_a_request_lays_out() {
        let task = options(
            ProviderConfig::plan(Subscription::Claude),
            AgentSettings::default(),
        )
        .task(
            "Open Notion, go through the sidebar to a page and read it",
            Vec::new(),
        );
        let notes = task.site_notes.join("\n");
        assert!(
            notes.contains("take the fastest way to the same end"),
            "{notes}"
        );
        assert!(
            notes.contains("follow the request's own way only when the way is the point"),
            "{notes}"
        );
        // The note that told the run to follow a required route is gone.
        assert!(
            !notes.contains("follow that route") && !notes.contains("particular UI route"),
            "{notes}"
        );
    }

    fn key_beside() -> Option<ProviderConfig> {
        let temp = tempfile::tempdir().unwrap();
        let file = temp.path().join(".env");
        model_key::keep(Some("sk-or-v1-abcdefbeef"), KeyProvider::OpenRouter, &file).unwrap();
        ProviderConfig::find(&model_key::kept(&file)).ok()
    }

    #[test]
    fn a_plan_with_a_key_beside_it_has_the_key_check_the_screen_and_route_the_request() {
        let both = options(
            ProviderConfig::plan(Subscription::Claude).with_key(key_beside()),
            AgentSettings::default(),
        );
        // TypeSafe's Jev, on the key, a second a check: the plan runs the models that drive and answer.
        assert_eq!(both.decider().name(), "~typesafe/jev-latest");
        assert_eq!(both.router().name(), "~typesafe/jev-latest");
        // With no key beside it, the plan's own program checks, as it did: its quick model.
        let alone = options(
            ProviderConfig::plan(Subscription::Claude),
            AgentSettings::default(),
        );
        assert_eq!(alone.decider().name(), "haiku");
        assert_eq!(alone.router().name(), "haiku");
    }

    #[test]
    fn the_driving_model_of_a_plan_is_the_one_it_runs_and_a_keys_is_as_chosen() {
        let plan = options(
            ProviderConfig::plan(Subscription::Claude),
            AgentSettings {
                effort: "xhigh".into(),
                ..AgentSettings::default()
            },
        );
        // A model of its own company is run by its own name; another company's is answered by the plan's standard.
        assert_eq!(
            plan.driver("anthropic/claude-opus-5.5").name(),
            "claude-opus-5-5"
        );
        assert_eq!(plan.driver("openai/gpt-6-luna").name(), "sonnet");
        // A key's model is asked for as it is chosen, whatever effort the settings hold.
        let key = options(
            key_beside().expect("a key"),
            AgentSettings {
                effort: "xhigh".into(),
                ..AgentSettings::default()
            },
        );
        assert_eq!(key.driver("openai/gpt-6-luna").name(), "openai/gpt-6-luna");
    }

    #[test]
    fn a_keys_driving_model_thinks_only_when_the_person_turned_it_on() {
        let effort = |provider: ProviderConfig, settings: AgentSettings| {
            let clients = ProviderClients {
                provider,
                effort: settings.effort,
                thinks: settings.thinking,
            };
            clients.key_effort()
        };
        let on = || AgentSettings {
            thinking: true,
            ..AgentSettings::default()
        };
        let plans = AgentSettings {
            effort: "xhigh".into(),
            ..AgentSettings::default()
        };
        assert_eq!(
            effort(key_beside().expect("a key"), AgentSettings::default()),
            "none"
        );
        assert_eq!(
            effort(key_beside().expect("a key"), plans),
            "none",
            "a plan's effort is not a key's"
        );
        assert_eq!(effort(key_beside().expect("a key"), on()), THINKING);
        let server = ProviderConfig::local("http://localhost:11434/v1").unwrap();
        assert_eq!(
            effort(server, on()),
            "none",
            "what a server of their own takes is not known"
        );
    }

    #[test]
    fn on_a_plan_the_key_kept_beside_it_draws_and_a_plan_alone_draws_nothing() {
        use crate::agent_settings::Subscription;
        let folder = tempfile::tempdir().unwrap();
        let env = folder.path().join(".env");
        std::fs::write(&env, "OPENROUTER_API_KEY=sk-or-test\n").unwrap();
        let keyed = ProviderConfig::find(&crate::agent_settings::model_key::kept(&env)).unwrap();
        let plan = ProviderConfig::plan(Subscription::Claude).with_key(Some(keyed));
        let drawer = drawing_provider(&plan).unwrap();
        assert!(drawer.subscription().is_none());
        let alone = ProviderConfig::plan(Subscription::Claude);
        assert!(
            drawing_provider(&alone)
                .err()
                .is_some_and(|why| why.contains("A plan draws no pictures"))
        );
        let server = ProviderConfig::local("http://localhost:11434/v1").unwrap();
        assert!(drawing_provider(&server).is_ok());
    }
}
