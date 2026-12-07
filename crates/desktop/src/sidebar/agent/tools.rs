use std::collections::HashMap;

use serde_json::Value;
use sid_harness::{ports::ToolPort, resource::ResourceKind, tools::Tool};

use crate::{
    private_data::{RecordKind, Store},
    services::{Action, Output},
};

pub(super) struct Tools {
    store: Option<Store>,
    targets: HashMap<String, Target>,
}

enum Target {
    Google(String, &'static str),
    Mcp(String, String),
}

impl Tools {
    pub(super) fn catalog(store: Option<Store>) -> Result<(Self, Vec<Tool>), String> {
        let mut tools = Self {
            store,
            targets: HashMap::new(),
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
                            "Read five recent inbox messages. Takes no arguments.",
                        ),
                        (
                            "Calendar",
                            "calendar",
                            "Google Calendar",
                            "Read upcoming calendar events. Takes no arguments.",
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
                        });
                    }
                }
                _ => {}
            }
        }
        Ok((tools, catalog))
    }
}

impl ToolPort for Tools {
    fn approved_read(&self, tool: &Tool) -> bool {
        let (Some(store), Some(Target::Mcp(id, name))) = (&self.store, self.targets.get(&tool.id))
        else {
            return false;
        };
        matches!(store.entry(id), Ok(Some(crate::private_data::Record::Mcp(server))) if server.approved_read(name))
    }

    fn call(&self, tool: &Tool, arguments: Value) -> Result<String, String> {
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
            None => return Err("The tool is unavailable in this run.".into()),
        };
        match action.perform(store)? {
            Output::Data { text, .. } => Ok(text),
            Output::Rows(_) => Err("The tool returned no data.".into()),
        }
    }
}
