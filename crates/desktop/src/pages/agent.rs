//! Settings > You and the Agent: what the page shows of the agent's settings and the model key,
//! and the changes it posts back. A change is answered with what the page shows now, as JSON, so
//! the page is updated in place as the reference app updates its view.

use std::collections::HashMap;

use browser_core::AgentSettings;
use engine_cef::InternalPage;
use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::agent_settings::{AgentHub, KeyProvider, KeyResult, model_key};

use super::{Pages, State};

/// The most a typed model id or text may be.
const MAX_TEXT: usize = 200;
/// The most a pasted key may be.
const MAX_KEY: usize = 512;

/// What the page asks of its window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AgentRequest {
    /// Show Sid's `.env` file, or the folder it would be in.
    RevealKey,
    /// Open the folder the runs are kept in.
    OpenRuns,
    /// Show or hide the agent panel.
    ShowPanel(bool),
}

/// What the page shows.
#[derive(Clone, Default)]
pub(super) struct AgentView {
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
    /// The folder the runs are kept in.
    pub runs: Option<std::path::PathBuf>,
    catalog: CatalogSummary,
}

#[derive(Clone, Default)]
struct CatalogSummary {
    version: u64,
    loading: bool,
    failure: Option<String>,
    count: usize,
}

impl AgentView {
    pub(super) fn read(hub: &AgentHub, running: bool, show_panel: bool, incognito: bool) -> Self {
        let keys = hub.keys();
        let kept = KeyProvider::ALL
            .into_iter()
            .filter_map(|provider| Some((provider, model_key::masked(keys.get(provider)?))))
            .collect();
        let catalog = hub.catalog();
        Self {
            runs: (!incognito).then(|| hub.runs_folder()),
            settings: hub.settings(),
            running,
            show_panel,
            incognito,
            kept,
            in_use: keys.in_use(),
            key_result: hub.key_result(),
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

    pub(super) fn keeps(&self, provider: KeyProvider) -> bool {
        self.masked(provider).is_some()
    }

    /// Which key the agent runs on, and the other one kept beside it.
    pub(super) fn key_status(&self) -> String {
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
    pub(super) fn json(&self) -> Value {
        let settings = &self.settings;
        json!({
            "models": {
                "driving": settings.driving_model(),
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

/// The list, with the models only when the page has an older version of it.
fn catalog_json(hub: &AgentHub, known: &str) -> Value {
    let catalog = hub.catalog();
    let mut answer = json!({
        "version": catalog.version,
        "loading": catalog.loading,
        "failure": catalog.failure,
        "count": catalog.models.len(),
    });
    if known.parse::<u64>().ok() != Some(catalog.version) {
        answer["models"] = json!(catalog.models.as_ref());
    }
    answer
}

/// A model id as chosen from the list or typed: no spaces, and only the marks ids use.
fn valid_model(value: &str) -> bool {
    value.len() <= MAX_TEXT
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_./:@~+".contains(&byte))
}

/// The settings change a posted form asks for. `None` when it asks for something else.
fn change(hub: &AgentHub, name: &str, field: &dyn Fn(&str) -> String) -> Option<()> {
    match name {
        "state" => {}
        "model" => {
            let value = field("value");
            if !valid_model(&value) {
                return None;
            }
            let role = field("role");
            if role == "driving" && value.is_empty() {
                return None;
            }
            let slot: fn(&mut AgentSettings) -> &mut String = match role.as_str() {
                "driving" => |settings| &mut settings.driving,
                "planning" => |settings| &mut settings.planning,
                "quick" => |settings| &mut settings.quick,
                "deep" => |settings| &mut settings.deep,
                "image" => |settings| &mut settings.image,
                "summary" => |settings| &mut settings.summary,
                _ => return None,
            };
            hub.change(|settings| *slot(settings) = value);
        }
        "text" => {
            let value = field("value");
            if value.len() > MAX_TEXT || value.chars().any(char::is_control) {
                return None;
            }
            match field("field").as_str() {
                "decider" => hub.change(|settings| settings.decider = value),
                "search" => hub.change(|settings| settings.search = value),
                "local_server" => {
                    let value = value.trim().to_owned();
                    if !value.is_empty()
                        && !url::Url::parse(&value)
                            .is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
                    {
                        return None;
                    }
                    hub.change(|settings| settings.local_server = value)
                }
                _ => return None,
            }
        }
        _ => return None,
    }
    Some(())
}

impl Pages {
    /// What the page of this window shows now.
    pub(super) fn agent_view(&self, state: &State) -> AgentView {
        if state.incognito {
            return AgentView {
                incognito: true,
                ..AgentView::default()
            };
        }
        AgentView::read(
            &state.hub,
            state.agent_running,
            state.snapshot.agent_open,
            state.incognito,
        )
    }

    /// The same, for the window to tell its open pages.
    pub(crate) fn agent_state(&self, running: bool, show_panel: bool) -> Value {
        let mut state = self.lock();
        state.agent_running = running;
        AgentView::read(&state.hub, running, show_panel, state.incognito).json()
    }

    pub(crate) fn take_agent_requests(&self) -> Vec<AgentRequest> {
        std::mem::take(&mut self.lock().agent_requests)
    }

    /// A change posted to `sid://settings/apply/agent/<name>`.
    pub(super) fn apply_agent(&self, name: &str, form: Option<&str>) -> InternalPage {
        let Some(form) = form else {
            return refused(403, "Open Settings to change this preference.");
        };
        let mut fields: HashMap<String, String> = url::form_urlencoded::parse(form.as_bytes())
            .into_owned()
            .collect();
        // A pasted key is wiped once it has been handed over.
        let key = (name == "key-keep")
            .then(|| fields.remove("value"))
            .flatten()
            .map(Zeroizing::new);
        let field = |name: &str| fields.get(name).cloned().unwrap_or_default();
        let mut state = self.lock();
        if state.incognito {
            return refused(403, "The agent is unavailable in private windows.");
        }
        let hub = state.hub.clone();
        let request = field("request");
        let asked = !request.is_empty() && request.len() <= 64;
        match name {
            "catalog" => {
                match field("action").as_str() {
                    "open" => hub.refresh_catalog(false),
                    "refresh" => hub.refresh_catalog(true),
                    "read" => {}
                    _ => return refused(400, "The model list was not asked for."),
                }
                drop(state);
                return answer(200, &catalog_json(&hub, &field("version")));
            }
            "key-keep" => {
                let provider = KeyProvider::from_key(&field("provider"));
                let key = key.map(|key| Zeroizing::new(key.trim().to_owned()));
                let (Some(provider), Some(key), true) = (provider, key, asked) else {
                    return refused(400, "No key was given.");
                };
                if key.is_empty() || key.len() > MAX_KEY {
                    return refused(400, "No key was given.");
                }
                hub.keep_key(provider, key, request);
            }
            "key-remove" => {
                let (Some(provider), true) = (KeyProvider::from_key(&field("provider")), asked)
                else {
                    return refused(400, "No key was named.");
                };
                hub.remove_key(provider, request);
            }
            "reveal" => state.agent_requests.push(match field("target").as_str() {
                "env" => AgentRequest::RevealKey,
                "runs" => AgentRequest::OpenRuns,
                _ => return refused(400, "That folder is not one of Sid's."),
            }),
            "panel" => {
                let open = match field("value").as_str() {
                    "on" => true,
                    "off" => false,
                    _ => return refused(400, "Choose on or off."),
                };
                state.snapshot.agent_open = open;
                state.agent_requests.push(AgentRequest::ShowPanel(open));
            }
            name => {
                if change(&hub, name, &field).is_none() {
                    return refused(400, "Check the values and try again.");
                }
            }
        }
        answer(200, &self.agent_view(&state).json())
    }
}

fn refused(status: i32, why: &'static str) -> InternalPage {
    answer(status, &json!({ "error": crate::locale::t(why) }))
}

fn answer(status: i32, value: &Value) -> InternalPage {
    InternalPage {
        status,
        mime: "application/json".into(),
        body: value.to_string().into_bytes(),
        redirect: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> String + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
                .unwrap_or_default()
        }
    }

    #[test]
    fn the_page_changes_only_the_models_it_names() {
        let temp = tempfile::tempdir().unwrap();
        let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
        let apply = |name: &str, pairs: &[(&str, &str)]| change(&hub, name, &fields(pairs));
        assert!(
            apply(
                "model",
                &[("role", "quick"), ("value", "openai/gpt-6-mini")]
            )
            .is_some()
        );
        assert!(apply("model", &[("role", "deep"), ("value", "a b")]).is_none());
        assert!(apply("model", &[("role", "driving"), ("value", "")]).is_none());
        assert!(apply("model", &[("role", "other"), ("value", "x/y")]).is_none());
        assert!(
            apply(
                "text",
                &[("field", "decider"), ("value", "~typesafe/jev-latest")]
            )
            .is_some()
        );
        assert!(apply("text", &[("field", "search"), ("value", "line\nbreak")]).is_none());
        assert!(apply("theme", &[]).is_none());
        let settings = hub.settings();
        assert_eq!(settings.quick, "openai/gpt-6-mini");
        assert_eq!(settings.decider, "~typesafe/jev-latest");
        assert_eq!(settings.deep, "");
        assert!(apply("model", &[("role", "quick"), ("value", "")]).is_some());
        assert_eq!(hub.settings().quick, "");
    }

    #[test]
    fn the_status_names_the_key_in_use_and_the_one_beside_it() {
        let temp = tempfile::tempdir().unwrap();
        let hub = AgentHub::start(temp.path(), AgentSettings::default()).unwrap();
        let view = || AgentView::read(&hub, false, true, false);
        assert_eq!(
            view().key_status(),
            "Not set. The agent runs on your own OpenRouter key, or an OpenAI key: paste one below."
        );
        model_key::keep(
            Some("sk-openai-abcdef1234"),
            KeyProvider::OpenAi,
            &hub.env_file(),
        )
        .unwrap();
        assert_eq!(
            view().key_status(),
            "The agent runs on your OpenAI key, sk-ope…1234."
        );
        model_key::keep(
            Some("sk-or-v1-abcdefbeef"),
            KeyProvider::OpenRouter,
            &hub.env_file(),
        )
        .unwrap();
        let shown = view();
        assert_eq!(
            shown.key_status(),
            "The agent runs on your OpenRouter key, sk-or-…beef. Your OpenAI key, sk-ope…1234, is kept too, and is used if OpenRouter's is removed."
        );
        let json = shown.json().to_string();
        assert!(!json.contains("abcdef"), "a key reached the page: {json}");
        assert_eq!(shown.json()["key"]["inUse"], "openrouter");
        assert_eq!(
            shown.json()["key"]["kept"],
            serde_json::json!(["openrouter", "openai"])
        );
    }
}
