use serde_json::Value;

use crate::private_data::{Change, Record, RecordKind, Store, Summary};

use super::mcp::Server;

pub(crate) enum Action {
    ConnectGoogle {
        gmail: bool,
        calendar: bool,
        sheets: bool,
    },
    CancelGoogle,
    GoogleData {
        id: String,
        service: String,
    },
    DisconnectGoogle(String),
    SaveMcp(Server),
    RefreshMcp(String),
    SetMcpEnabled {
        id: String,
        enabled: bool,
    },
    RemoveMcp(String),
    CallMcp {
        id: String,
        tool: String,
        arguments: Value,
    },
}

pub(crate) enum Output {
    Rows(Vec<Summary>),
    Data {
        title: String,
        text: String,
        rows: Option<Vec<Summary>>,
    },
}

impl Action {
    pub(crate) fn perform(self, store: &Store) -> Result<Output, String> {
        match self {
            Self::ConnectGoogle { .. } | Self::CancelGoogle => {
                Err("The browser window must start Google sign-in.".into())
            }
            Self::GoogleData { id, service } => {
                let Some(Record::Google(mut account)) = store.entry(&id)? else {
                    return Err("This Google account is no longer connected.".into());
                };
                let text = account.recent(&service)?;
                let rows = store.update(Change::Save {
                    id: Some(id),
                    record: Record::Google(account),
                })?;
                let title = if service == "gmail" {
                    "Recent Gmail messages"
                } else {
                    "Upcoming Google Calendar events"
                };
                Ok(Output::Data {
                    title: title.into(),
                    text,
                    rows: Some(rows),
                })
            }
            Self::DisconnectGoogle(id) => {
                let Some(Record::Google(account)) = store.entry(&id)? else {
                    return Err("This Google account is no longer connected.".into());
                };
                account.revoke()?;
                Ok(Output::Rows(store.update(Change::Delete {
                    id,
                    kind: RecordKind::Google,
                })?))
            }
            Self::SaveMcp(mut server) => {
                server.refresh()?;
                save_server(store, None, server)
            }
            Self::RefreshMcp(id) => {
                let mut server = server(store, &id)?;
                server.refresh()?;
                save_server(store, Some(id), server)
            }
            Self::SetMcpEnabled { id, enabled } => {
                let mut server = server(store, &id)?;
                server.enabled = enabled;
                save_server(store, Some(id), server)
            }
            Self::RemoveMcp(id) => {
                // A sign-in is taken back at the server first, where it offers that.
                if let Ok(server) = server(store, &id) {
                    server.sign_out();
                }
                Ok(Output::Rows(store.update(Change::Delete {
                    id,
                    kind: RecordKind::Mcp,
                })?))
            }
            Self::CallMcp {
                id,
                tool,
                arguments,
            } => {
                let mut server = server(store, &id)?;
                let reply = server.call(&tool, arguments);
                // A sign-in's renewed token is kept, whatever the tool answered.
                if server.renewed {
                    let name = server.name.clone();
                    save_server(store, Some(id.clone()), server)?;
                    server = self::server(store, &id)
                        .map_err(|_| format!("{name} is no longer connected."))?;
                }
                let reply = reply?;
                if reply["isError"] == true {
                    return Err(reply["content"]
                        .as_array()
                        .and_then(|content| content.iter().find_map(|item| item["text"].as_str()))
                        .unwrap_or("The MCP tool reported a failure.")
                        .to_owned());
                }
                let title = format!("{} · {tool}", server.name);
                let text = serde_json::to_string_pretty(&reply)
                    .map_err(|_| "Could not read the tool response.")?;
                Ok(Output::Data {
                    title,
                    text,
                    rows: None,
                })
            }
        }
    }
}

fn server(store: &Store, id: &str) -> Result<Server, String> {
    match store.entry(id)? {
        Some(Record::Mcp(server)) => Ok(server),
        _ => Err("This MCP server is no longer connected.".into()),
    }
}

fn save_server(store: &Store, id: Option<String>, server: Server) -> Result<Output, String> {
    Ok(Output::Rows(store.update(Change::Save {
        id,
        record: Record::Mcp(server),
    })?))
}
