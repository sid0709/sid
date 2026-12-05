//! Groups the open tabs with the agent's quick model: the tab bar asks for it, and the model
//! answers with the groups it sees. Nothing is sent but each open tab's title and host.

use std::collections::HashSet;

use browser_core::{DEFAULT_AGENT_MODEL, NEW_TAB, TabId, model_id};
use gpui::{AppContext as _, Context, Window};
use serde_json::Value;
use sid_harness::{
    openrouter::OpenRouter,
    ports::{Message, Model, ModelRequest, Role},
};

use super::{BrowserWindow, context_tabs::site};
use crate::agent_settings::AgentHub;

const SYSTEM: &str = "You group a person's open browser tabs by what they are about. Reply with only JSON in the form {\"groups\":[{\"name\":\"two or three words\",\"tabs\":[0,2]}]}, using the numbers given. A tab goes in at most one group. Leave out tabs that fit no group. Use at most six groups, each with at least two tabs.";
const MAX_NAME: usize = 24;

impl BrowserWindow {
    pub(crate) fn group_tabs_with_ai(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_popup(window, cx);
        if !self.uses_ai() {
            return;
        }
        let tabs: Vec<(TabId, String)> = self
            .tabs
            .visible()
            .filter(|tab| !tab.pinned && tab.group.is_none() && tab.address != NEW_TAB)
            .map(|tab| {
                let host = site(&tab.address).unwrap_or_default();
                (tab.id, format!("{} — {}", tab.label(), host))
            })
            .collect();
        if tabs.len() < 2 {
            self.context_error(
                "Nothing to group",
                "Open at least two tabs that are not in a group.",
                window,
                cx,
            );
            return;
        }
        let settings = cx.global::<AgentHub>().settings();
        let client = match cx.global::<AgentHub>().provider() {
            Ok(provider) => {
                provider.model(model_id(&settings.quick).unwrap_or(DEFAULT_AGENT_MODEL))
            }
            Err(error) => {
                self.context_error("Could not group the tabs", &error, window, cx);
                return;
            }
        };
        let ids: Vec<TabId> = tabs.iter().map(|(id, _)| *id).collect();
        let text = tabs
            .iter()
            .enumerate()
            .map(|(index, (_, text))| format!("{index}: {text}"))
            .collect::<Vec<_>>()
            .join("\n");
        let answer = cx.background_spawn(async move { ask(&client, &text) });
        cx.spawn_in(window, async move |view, cx| {
            let answer = answer.await;
            let _ = view.update_in(cx, |view, window, cx| {
                view.apply_ai_groups(&ids, answer, window, cx)
            });
        })
        .detach();
    }

    fn apply_ai_groups(
        &mut self,
        ids: &[TabId],
        answer: Result<Vec<(String, Vec<usize>)>, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match answer {
            Ok(groups) if !groups.is_empty() => {
                for (name, members) in groups {
                    let members: Vec<TabId> = members
                        .into_iter()
                        .filter_map(|index| ids.get(index).copied())
                        .collect();
                    let title = self.tabs.unique_group_title(&name);
                    let color = self.tabs.fresh_group_color();
                    self.tabs.group_tabs(&members, &title, color);
                }
                cx.notify();
            }
            Ok(_) => self.context_error(
                "No groups found",
                "The model found no tabs that belong together.",
                window,
                cx,
            ),
            Err(error) => {
                self.context_error("Could not group the tabs", &error, window, cx);
            }
        }
    }
}

/// Asks the model for groups over the numbered lines, and reads its answer. The numbers are
/// the indexes of the lines, which are looked up again by the caller.
fn ask(client: &OpenRouter, lines: &str) -> Result<Vec<(String, Vec<usize>)>, String> {
    let response = client
        .complete(ModelRequest {
            messages: vec![
                Message {
                    role: Role::System,
                    text: SYSTEM.into(),
                    cache: true,
                    ..Message::default()
                },
                Message {
                    role: Role::User,
                    text: lines.into(),
                    ..Message::default()
                },
            ],
            ..ModelRequest::default()
        })
        .map_err(|error| error.to_string())?;
    parse(&response.content)
}

/// Reads the groups out of an answer, which may have words around the JSON.
fn parse(answer: &str) -> Result<Vec<(String, Vec<usize>)>, String> {
    let start = answer.find('{');
    let end = answer.rfind('}');
    let (Some(start), Some(end)) = (start, end) else {
        return Err("The model did not answer with groups.".into());
    };
    let value: Value = serde_json::from_str(&answer[start..=end])
        .map_err(|_| "The model did not answer with groups.".to_owned())?;
    let mut seen = HashSet::new();
    let groups = value["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|group| {
            let name = group["name"].as_str()?.trim();
            if name.is_empty() || name.chars().count() > MAX_NAME {
                return None;
            }
            let members: Vec<usize> = group["tabs"]
                .as_array()?
                .iter()
                .filter_map(|index| usize::try_from(index.as_u64()?).ok())
                .filter(|index| seen.insert(*index))
                .collect();
            (members.len() >= 2).then(|| (name.to_owned(), members))
        })
        .collect();
    Ok(groups)
}
