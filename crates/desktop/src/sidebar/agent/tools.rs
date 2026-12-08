use std::collections::HashMap;

use serde_json::Value;
use sid_harness::{ports::ToolPort, resource::ResourceKind, tools::Tool};

use crate::{
    clock::{self, CurrentTime},
    private_data::{RecordKind, Store},
    services::{Action, Output},
};

pub(super) struct Tools {
    store: Option<Store>,
    targets: HashMap<String, Target>,
    /// When the task these tools are for began, which the clock tool says along with the time.
    began: CurrentTime,
}

enum Target {
    Google(String, &'static str),
    Mcp(String, String),
    /// The computer's clock (`getCurrentTime`).
    Clock,
}

/// Whether a run has the tools of a connected app, or of a server the person added. The computer's
/// clock, which every run has, is not one of them: a request that only needs the clock is no
/// request about the person's apps, and has no plan of stages that apps carry out.
pub(super) fn has_connected(tools: &[Tool]) -> bool {
    tools.iter().any(|tool| tool.id != clock::TOOL_ID)
}

impl Tools {
    pub(super) fn catalog(store: Option<Store>) -> Result<(Self, Vec<Tool>), String> {
        let mut tools = Self {
            store,
            targets: HashMap::new(),
            began: clock::get_current_time(),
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
                            reaches: Vec::new(),
                        });
                    }
                }
                _ => {}
            }
        }
        Ok((tools, catalog))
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
        // The clock reads nothing of the person's; a call of a connected app or server asks first.
        matches!(self.targets.get(&tool.id), Some(Target::Clock))
    }

    fn writes(&self, _tool: &Tool) -> bool {
        false
    }

    fn call(&self, tool: &Tool, arguments: Value) -> Result<String, String> {
        if let Some(Target::Clock) = self.targets.get(&tool.id) {
            // It takes no arguments, and whatever the model sends with the call is left unread.
            return Ok(clock::tool_answer(Some(&self.began)));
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
            Some(Target::Clock) | None => {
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
