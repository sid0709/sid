//! What the page shows of the agent's settings, and how it tells it to the page's script.

use super::*;
use crate::agent_settings::spend::Credit;

/// What the page shows.
#[derive(Clone, Default)]
pub(crate) struct AgentView {
    pub settings: AgentSettings,
    /// Whether this window has a run on, which holds the driving model.
    pub running: bool,
    pub show_panel: bool,
    pub incognito: bool,
    /// The providers whose key is kept, each with the key as it may be shown.
    pub kept: Vec<(KeyProvider, String)>,
    /// The provider whose key the agent runs on.
    pub in_use: Option<KeyProvider>,
    pub key_result: Option<KeyResult>,
    /// Whether the OpenRouter key can be used, and the money left for it.
    pub credit: Credit,
    /// The plan the person chose to run the agent on, in place of a key.
    pub subscription: Option<Subscription>,
    /// What the program of each plan said when it was last asked.
    pub plans: Vec<(Subscription, PlanStatus)>,
    /// Whether a model server of their own is set, which takes every call.
    pub server: bool,
    pub(super) catalog: CatalogSummary,
}

#[derive(Clone, Default)]
pub(super) struct CatalogSummary {
    version: u64,
    loading: bool,
    failure: Option<String>,
    count: usize,
}

impl AgentView {
    pub(in crate::pages) fn read(
        hub: &AgentHub,
        running: bool,
        show_panel: bool,
        incognito: bool,
    ) -> Self {
        let keys = hub.keys();
        let kept = KeyProvider::ALL
            .into_iter()
            .filter_map(|provider| Some((provider, model_key::masked(keys.get(provider)?))))
            .collect();
        let catalog = hub.catalog();
        let settings = hub.settings();
        Self {
            subscription: Subscription::from_key(&settings.subscription),
            plans: hub.plans(),
            server: !settings.local_server.trim().is_empty(),
            settings,
            running,
            show_panel,
            incognito,
            kept,
            in_use: keys.in_use(),
            key_result: hub.key_result(),
            credit: hub.credit(),
            catalog: CatalogSummary {
                version: catalog.version,
                loading: catalog.loading,
                failure: catalog.failure,
                count: catalog.models.len(),
            },
        }
    }

    fn masked(&self, provider: KeyProvider) -> Option<&str> {
        self.kept
            .iter()
            .find(|(kept, _)| *kept == provider)
            .map(|(_, masked)| masked.as_str())
    }

    pub(crate) fn keeps(&self, provider: KeyProvider) -> bool {
        self.masked(provider).is_some()
    }

    /// Which key the agent runs on, and the other one kept beside it.
    pub(crate) fn key_status(&self) -> String {
        if let Some(plan) = self.subscription.filter(|_| !self.server) {
            // A key kept beside the plan checks the screen, and runs everything when the plan is stopped.
            if let Some((provider, masked)) = self
                .in_use
                .and_then(|provider| Some((provider, self.masked(provider)?)))
            {
                return crate::locale::phrase(
                    "The agent's models run on your {} plan. Your {} key, {}, checks the screen, and runs everything when you stop using the plan.",
                    &[&plan.title(), &provider.title(), &masked],
                );
            }
            return crate::locale::phrase(
                "The agent runs on your {} plan. A key is used when you stop using the plan.",
                &[&plan.title()],
            );
        }
        let Some((provider, masked)) = self
            .in_use
            .and_then(|provider| Some((provider, self.masked(provider)?)))
        else {
            return crate::locale::t(
                "Not set. The agent runs on your own OpenRouter key, or an OpenAI key: paste one below.",
            )
            .into();
        };
        let mut said = crate::locale::phrase(
            "The agent runs on your {} key, {}.",
            &[&provider.title(), &masked],
        );
        if provider == KeyProvider::OpenRouter
            && let Some(other) = self.masked(KeyProvider::OpenAi)
        {
            said.push(' ');
            said.push_str(&crate::locale::phrase(
                "Your OpenAI key, {}, is kept too, and is used if OpenRouter's is removed.",
                &[&other],
            ));
        }
        said
    }

    /// What the page's script draws.
    pub(in crate::pages) fn json(&self) -> Value {
        let settings = &self.settings;
        json!({
            "models": {
                "driving": settings.driving_model(),
                "captcha": settings.captcha_model(),
                "planning": settings.planning,
                "quick": settings.quick,
                "deep": settings.deep,
                "image": settings.image,
                "summary": settings.summary,
                "decider": settings.decider,
                "search": settings.search,
            },
            "running": self.running,
            "showPanel": self.show_panel,
            "incognito": self.incognito,
            "key": {
                "detail": self.key_status(),
                "kept": self.kept.iter().map(|(provider, _)| provider.key()).collect::<Vec<_>>(),
                "inUse": self.in_use.map(KeyProvider::key),
            },
            "plans": self.plans_json(),
            "plan": self.plan_json(),
            "keyResult": self.key_result.as_ref().map(|result| json!({
                "request": result.request,
                "ok": result.ok,
                "message": result.message,
            })),
            "catalog": {
                "version": self.catalog.version,
                "loading": self.catalog.loading,
                "failure": self.catalog.failure,
                "count": self.catalog.count,
            },
        })
    }
}

impl AgentView {
    /// What the page shows of the models while the agent runs on a plan, none otherwise: only that company's models are
    /// listed, the model the settings name may be of another company (the plan then runs its standard), and the program
    /// takes efforts of its own. The words are the window's too.
    fn plan_json(&self) -> Value {
        let Some(plan) = self.subscription.filter(|_| !self.server) else {
            return Value::Null;
        };
        let driving = self.settings.driving_model();
        let (shown, note) = if plan.runs(driving) {
            (driving.to_owned(), String::new())
        } else {
            (
                plan.standard_title()
                    .unwrap_or(plan.program_title())
                    .to_owned(),
                plan.standard_note(),
            )
        };
        json!({
            "vendor": plan.vendor(),
            "driving": shown,
            "note": note,
            "price": plan.price_note(),
            "reasoning": plan.efforts().join(", "),
            "effort": {
                "label": Subscription::effort_heading(),
                "help": Subscription::effort_help(),
                "current": plan.effort_or_least(&self.settings.effort),
                "items": plan.efforts().iter().map(|effort| json!({
                    "key": effort,
                    "label": Subscription::effort_title(effort),
                })).collect::<Vec<_>>(),
            },
        })
    }

    /// What the page shows of the plans: which one runs the agent, and what each one's program
    /// said, in the words the page shows, so that the page's script holds none of its own.
    fn plans_json(&self) -> Value {
        let chosen = self.subscription.filter(|_| !self.server);
        json!({
            "chosen": chosen.map(Subscription::key),
            "server": self.server,
            "items": self.plans.iter().map(|(plan, status)| json!({
                "key": plan.key(),
                "title": plan.title(),
                "status": plan_state(status),
                "detail": plan_detail(*plan, status),
            })).collect::<Vec<_>>(),
        })
    }
}

/// How the page's script tells the states of a plan apart.
fn plan_state(status: &PlanStatus) -> &'static str {
    match status {
        PlanStatus::Checking => "checking",
        PlanStatus::Missing => "missing",
        PlanStatus::SignedOut => "signedOut",
        PlanStatus::Ready(_) => "ready",
        PlanStatus::Failed(_) => "failed",
    }
}

/// What a plan's program said, as a sentence for the person.
pub(crate) fn plan_detail(plan: Subscription, status: &PlanStatus) -> String {
    use crate::locale::phrase;
    let program = plan.program_title();
    match status {
        PlanStatus::Checking => phrase("Looking for {}…", &[&program]),
        PlanStatus::Missing => phrase(
            "{} was not found on this computer. Install it, sign in with “{}”, then check again.",
            &[&program, &plan.sign_in()],
        ),
        PlanStatus::SignedOut => phrase(
            "{} is there, but you are not signed in. Run “{}” in a terminal, then check again.",
            &[&program, &plan.sign_in()],
        ),
        PlanStatus::Ready(Login::Plan(Some(name))) => {
            phrase("Signed in with {} {}.", &[&plan.title(), name])
        }
        PlanStatus::Ready(Login::Plan(None)) => {
            phrase("Signed in with your {} plan.", &[&plan.title()])
        }
        PlanStatus::Ready(Login::Key) => phrase(
            "{} is signed in with an API key, not a plan: its calls are billed to that key.",
            &[&program],
        ),
        PlanStatus::Failed(why) => phrase("{} could not be checked: {}", &[&program, why]),
    }
}
