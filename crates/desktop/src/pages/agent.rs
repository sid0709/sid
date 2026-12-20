//! Settings > You and the Agent: what the page shows of the agent's settings and the model key,
//! and the changes it posts back. A change is answered with what the page shows now, as JSON, so
//! the page is updated in place as the reference app updates its view.

use std::collections::HashMap;

use browser_core::AgentSettings;
use engine_cef::InternalPage;
use serde_json::{Value, json};
use zeroize::Zeroizing;

use crate::agent_settings::{
    AgentHub, KeyProvider, KeyResult, PlanStatus, Subscription, model_key, subscription::Login,
};

use super::{Pages, State};

mod change;
mod view;

use change::{catalog_json, change};
pub(crate) use view::{AgentView, plan_detail};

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

    /// What Settings drawn in GPUI shows of the agent now, given whether a run is on in the window
    /// and whether its panel is open. It is read while the page is drawn, with the lock of the
    /// pages held, so it does not ask for it (`locked.rs`).
    pub(crate) fn agent_now(&self, running: bool, show_panel: bool) -> AgentView {
        if self.incognito {
            return AgentView {
                incognito: true,
                ..AgentView::default()
            };
        }
        AgentView::read(&self.hub, running, show_panel, self.incognito)
    }

    /// A change from Settings drawn in GPUI, as the page posts it to
    /// `sid://settings/apply/agent/<name>`: what was refused, when it was.
    pub(crate) fn change_agent(&self, name: &str, fields: &[(&str, &str)]) -> Result<(), String> {
        let mut form = url::form_urlencoded::Serializer::new(String::new());
        for (field, value) in fields {
            form.append_pair(field, value);
        }
        let page = self.apply_agent(name, Some(&form.finish()));
        if page.status == 200 {
            return Ok(());
        }
        Err(serde_json::from_slice::<Value>(&page.body)
            .ok()
            .and_then(|answer| answer["error"].as_str().map(str::to_owned))
            .unwrap_or_default())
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
            "plans" => match field("action").as_str() {
                "open" => hub.refresh_plans(false),
                "refresh" => hub.refresh_plans(true),
                "read" => {}
                _ => return refused(400, "The plans were not asked for."),
            },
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
mod tests;
