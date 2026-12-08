use std::{collections::HashMap, sync::Arc};

use serde_json::Value;
use sid_harness::{ports::ToolPort, resource::ResourceKind, tools::Tool};

use super::session::Channel;
use crate::{
    clock::{self, CurrentTime},
    private_data::{RecordKind, Store},
    services::{Action, Output, notion_session},
};

pub(super) struct Tools {
    store: Option<Store>,
    targets: HashMap<String, Target>,
    /// The person's own Notion session, when the profile holds one (`session.rs`).
    notion: Option<Arc<Channel>>,
    /// When the task these tools are for began, which the clock tool says along with the time.
    began: CurrentTime,
    /// The same moment for Notion, which lets a run take back what it wrote since and nothing older.
    notion_run: notion_session::Run,
}

enum Target {
    Google(String, &'static str),
    Mcp(String, String),
    /// A tool of the signed-in Notion session, by its name.
    Notion(String),
    /// The computer's clock (`getCurrentTime`).
    Clock,
}

/// Whether a run has the tools of a connected app, or of a server the person added. The computer's
/// clock, which every run has, is not one of them: a request that only needs the clock is no
/// request about the person's apps, and has no plan of stages that apps carry out.
pub(super) fn has_connected(tools: &[Tool]) -> bool {
    tools.iter().any(|tool| tool.id != clock::TOOL_ID)
}

/// How a Notion tool is titled for the person, by its name.
fn notion_title(name: &str) -> &'static str {
    match name {
        "notion_search" => "Notion · search pages",
        "notion_page" => "Notion · read a page",
        "notion_query" => "Notion · read database rows",
        "notion_create_page" => "Notion · create a page",
        "notion_insert" => "Notion · add to a page",
        "notion_replace" => "Notion · change what was written",
        _ => "Notion",
    }
}

impl Tools {
    pub(super) fn catalog(store: Option<Store>) -> Result<(Self, Vec<Tool>), String> {
        let mut tools = Self {
            store,
            targets: HashMap::new(),
            notion: None,
            began: clock::get_current_time(),
            notion_run: notion_session::Run::begun_now(),
        };
        let mut catalog = Vec::new();
        let Some(store) = &tools.store else {
            return Ok((tools, catalog));
        };
        for row in store.summaries()? {
            match row.kind {
                RecordKind::Google => {
                    for (scope, service, label, description) in [
                        (
                            "Gmail",
                            "gmail",
                            "Gmail",
                            "Read the recent inbox messages, the newest first, as many as 500: who each is from, when, the subject and the start of what it says. Takes no arguments.",
                        ),
                        (
                            "Calendar",
                            "calendar",
                            "Google Calendar",
                            "Read the upcoming calendar events, the soonest first, as many as 2,500: when each starts and what it is called. Takes no arguments.",
                        ),
                    ] {
                        if row.detail.split(" · ").any(|value| value == scope) {
                            let id = format!("{service}-{}", row.id);
                            let title = format!("{label} · {}", row.title);
                            tools
                                .targets
                                .insert(id.clone(), Target::Google(row.id.clone(), service));
                            catalog.push(Tool {
                                id,
                                title,
                                description: description.into(),
                                kind: ResourceKind::App,
                                reaches: Vec::new(),
                            });
                        }
                    }
                }
                RecordKind::Mcp if row.enabled => {
                    // A connection that stands in for a site's pages says which (`Server::reaches`).
                    let reaches = match store.entry(&row.id) {
                        Ok(Some(crate::private_data::Record::Mcp(server))) => server.reaches(),
                        _ => Vec::new(),
                    };
                    for (index, name) in row.tools.into_iter().enumerate() {
                        let id = format!("mcp-{}-{index}", row.id);
                        let title = format!("{} · {name}", row.title);
                        let mut description = format!("Call {name} with an object of arguments.");
                        if let Some(details) = row.tool_details.get(&name) {
                            if !details.description.is_empty() {
                                description.push_str(&format!(" {}", details.description));
                            }
                            if let Some(schema) = &details.input_schema {
                                description.push_str(&format!(" Input schema: {schema}"));
                            }
                        }
                        tools
                            .targets
                            .insert(id.clone(), Target::Mcp(row.id.clone(), name.clone()));
                        catalog.push(Tool {
                            id,
                            title,
                            description,
                            kind: ResourceKind::Mcp,
                            reaches: reaches.clone(),
                        });
                    }
                }
                _ => {}
            }
        }
        Ok((tools, catalog))
    }
}

/// A Notion answer as the model reads it. A page's Markdown comes as it is, after its fields, rather than
/// as a JSON string full of escapes. Nothing of it is cut: a write's answer holds the page as it was read back,
/// whole, since what the page holds against what was written is what the readback is for (a readback that was
/// kept to its first 1200 characters could not show a difference after them).
fn present(reply: &Value) -> Result<String, String> {
    let mut fields = reply.clone();
    let body = fields
        .as_object_mut()
        .and_then(|fields| fields.remove("markdown"))
        .and_then(|markdown| markdown.as_str().map(str::to_owned));
    let head = serde_json::to_string_pretty(&fields)
        .map_err(|_| "Could not read the Notion response.".to_owned())?;
    Ok(match body {
        Some(markdown) => format!("{head}\n\nMarkdown of the page:\n{markdown}"),
        None => head,
    })
}

impl Tools {
    /// Adds the tools of the person's signed-in Notion session, which need no token, store or setup:
    /// the session is the profile's own, and `channel` makes the calls from a hidden page.
    pub(super) fn with_notion_session(&mut self, channel: Arc<Channel>) -> Vec<Tool> {
        self.notion = Some(channel);
        notion_session::catalog()
            .into_iter()
            .map(|(name, details)| {
                let id = format!("notion-session-{}", name.trim_start_matches("notion_"));
                let mut description = details.description;
                if let Some(schema) = &details.input_schema {
                    description.push_str(&format!(" Input schema: {schema}"));
                }
                let title = notion_title(&name).to_owned();
                self.targets.insert(id.clone(), Target::Notion(name));
                Tool {
                    id,
                    title,
                    description,
                    kind: ResourceKind::App,
                    reaches: notion_session::SITES
                        .iter()
                        .map(|site| (*site).to_owned())
                        .collect(),
                }
            })
            .collect()
    }
}

impl Tools {
    /// The computer's clock as a tool, which every run is given: the date and the time of day, and
    /// how long the task has run. It reads nothing of the person's and changes nothing, so a call
    /// is never put to them to allow.
    pub(super) fn with_clock(&mut self) -> Tool {
        self.targets
            .insert(clock::TOOL_ID.to_owned(), Target::Clock);
        Tool {
            id: clock::TOOL_ID.to_owned(),
            // In English, as the titles of the other tools are: the model reads it. The panel says it
            // in the person's language where it shows what the run did (`events.rs`).
            title: "Current time".to_owned(),
            description: clock::TOOL_DESCRIPTION.to_owned(),
            kind: ResourceKind::App,
            reaches: Vec::new(),
        }
    }
}

impl ToolPort for Tools {
    fn approved_read(&self, tool: &Tool) -> bool {
        if matches!(self.targets.get(&tool.id), Some(Target::Clock)) {
            return true;
        }
        if let Some(Target::Notion(name)) = self.targets.get(&tool.id) {
            // Reads of the person's own pages through their own session need no question; a write asks.
            return self.notion.is_some() && notion_session::is_read(name);
        }
        let (Some(store), Some(Target::Mcp(id, name))) = (&self.store, self.targets.get(&tool.id))
        else {
            return false;
        };
        matches!(store.entry(id), Ok(Some(crate::private_data::Record::Mcp(server))) if server.approved_read(name))
    }

    fn writes(&self, tool: &Tool) -> bool {
        // A tool of the person's own Notion session that is not a read creates or adds something: it is the one a call asks about first
        // (`approved_read`), and the one the request is asked about once, at the start, when it writes (`Agent::offer_tool_grant`).
        matches!(self.targets.get(&tool.id), Some(Target::Notion(name)) if !notion_session::is_read(name))
    }

    fn call(&self, tool: &Tool, arguments: Value) -> Result<String, String> {
        if let Some(Target::Clock) = self.targets.get(&tool.id) {
            // It takes no arguments, and whatever the model sends with the call is left unread.
            return Ok(clock::tool_answer(Some(&self.began)));
        }
        if let Some(Target::Notion(name)) = self.targets.get(&tool.id) {
            let channel = self
                .notion
                .as_ref()
                .ok_or("The signed-in Notion session is unavailable in this run.")?;
            let reply =
                notion_session::call_in(channel.as_ref(), name, &arguments, &self.notion_run)?;
            return present(&reply);
        }
        let store = self
            .store
            .as_ref()
            .ok_or("There is no connected profile.")?;
        let action = match self.targets.get(&tool.id) {
            Some(Target::Google(id, service)) => {
                if !arguments.as_object().is_some_and(|data| data.is_empty()) {
                    return Err("This Google tool takes no arguments.".into());
                }
                Action::GoogleData {
                    id: id.clone(),
                    service: (*service).into(),
                }
            }
            Some(Target::Mcp(id, name)) => Action::CallMcp {
                id: id.clone(),
                tool: name.clone(),
                arguments,
            },
            Some(Target::Notion(_) | Target::Clock) | None => {
                return Err("The tool is unavailable in this run.".into());
            }
        };
        match action.perform(store)? {
            Output::Data { text, .. } => Ok(text),
            Output::Rows(_) => Err("The tool returned no data.".into()),
        }
    }
}

#[cfg(test)]
mod clock_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod rehearsal;
