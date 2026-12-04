mod http;
mod stdio;

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26"];

#[derive(Deserialize, Serialize)]
pub(crate) struct Server {
    pub(crate) name: String,
    pub(crate) enabled: bool,
    pub(crate) tools: Vec<String>,
    transport: Transport,
}

#[derive(Deserialize, Serialize)]
enum Transport {
    Http {
        endpoint: String,
        token: String,
    },
    Stdio {
        program: PathBuf,
        arguments: Vec<String>,
    },
}

impl Drop for Transport {
    fn drop(&mut self) {
        if let Self::Http { token, .. } = self {
            zeroize::Zeroize::zeroize(token);
        }
    }
}

impl Server {
    pub(crate) fn new(
        name: &str,
        target: &str,
        transport: &str,
        arguments: &str,
        token: &str,
    ) -> Option<Self> {
        let name = name.trim();
        if name.is_empty() || name.len() > 80 || name.chars().any(char::is_control) {
            return None;
        }
        let transport = match transport {
            "http" => {
                let mut endpoint = url::Url::parse(target.trim()).ok()?;
                let loopback = matches!(
                    endpoint.host_str(),
                    Some("localhost" | "127.0.0.1" | "[::1]")
                );
                let http = endpoint.scheme() == "https" || endpoint.scheme() == "http" && loopback;
                if !http
                    || !endpoint.has_host()
                    || !endpoint.username().is_empty()
                    || endpoint.password().is_some()
                    || token.len() > 1024
                    || !token.bytes().all(|byte| byte.is_ascii_graphic())
                {
                    return None;
                }
                endpoint.set_fragment(None);
                Transport::Http {
                    endpoint: endpoint.into(),
                    token: token.into(),
                }
            }
            "stdio" => {
                let program = Path::new(target.trim());
                if !program.is_absolute() {
                    return None;
                }
                let arguments = if arguments.trim().is_empty() {
                    Vec::new()
                } else {
                    serde_json::from_str::<Vec<String>>(arguments).ok()?
                };
                if arguments.len() > 30
                    || arguments
                        .iter()
                        .any(|arg| arg.len() > 500 || arg.contains('\0'))
                {
                    return None;
                }
                Transport::Stdio {
                    program: program.to_owned(),
                    arguments,
                }
            }
            _ => return None,
        };
        Some(Self {
            name: name.into(),
            enabled: true,
            tools: Vec::new(),
            transport,
        })
    }

    pub(crate) fn status(&self) -> String {
        let transport = match self.transport {
            Transport::Http { .. } => "HTTP",
            Transport::Stdio { .. } => "Local program",
        };
        format!(
            "{transport} · {}",
            if self.enabled { "Enabled" } else { "Disabled" }
        )
    }

    pub(crate) fn refresh(&mut self) -> Result<(), String> {
        let tools = {
            let mut session = self.session()?;
            tool_names(&mut *session)?
        };
        self.tools = tools;
        Ok(())
    }

    pub(crate) fn call(&self, tool: &str, arguments: Value) -> Result<Value, String> {
        if !self.enabled || !self.tools.iter().any(|name| name == tool) || !arguments.is_object() {
            return Err(
                "Select a tool from an enabled server and provide an object of arguments.".into(),
            );
        }
        let mut connection = self.session()?;
        if !tool_names(&mut *connection)?
            .iter()
            .any(|name| name == tool)
        {
            return Err("The server no longer provides this tool.".into());
        }
        connection.request("tools/call", json!({"name": tool, "arguments": arguments}))
    }

    fn session(&self) -> Result<Box<dyn Connection + '_>, String> {
        let mut connection: Box<dyn Connection> = match &self.transport {
            Transport::Http { endpoint, token } => Box::new(http::Http::new(endpoint, token)),
            Transport::Stdio { program, arguments } => {
                Box::new(stdio::Stdio::launch(program, arguments)?)
            }
        };
        let response = connection.request(
            "initialize",
            json!({
                "protocolVersion": VERSIONS[0],
                "capabilities": {},
                "clientInfo": {"name":"Sid", "version":env!("CARGO_PKG_VERSION")},
            }),
        )?;
        let version = response["protocolVersion"]
            .as_str()
            .filter(|version| VERSIONS.contains(version))
            .ok_or("The MCP server selected an unsupported protocol version.")?;
        if response.pointer("/capabilities/tools").is_none() {
            return Err("The MCP server does not expose tools.".into());
        }
        connection.set_version(version);
        connection.notify("notifications/initialized")?;
        Ok(connection)
    }
}

fn tool_names(connection: &mut dyn Connection) -> Result<Vec<String>, String> {
    let mut cursor = None;
    let mut names = Vec::new();
    for _ in 0..8 {
        let args = cursor.map_or_else(|| json!({}), |cursor| json!({"cursor": cursor}));
        let list = connection.request("tools/list", args)?;
        let tools = list["tools"]
            .as_array()
            .ok_or("The server returned an invalid tool list.")?;
        names.extend(
            tools
                .iter()
                .filter_map(|tool| tool["name"].as_str())
                .filter(|name| valid_tool(name))
                .map(str::to_owned)
                .take(250),
        );
        cursor = list["nextCursor"].as_str().map(str::to_owned);
        if cursor.is_none() || names.len() >= 250 {
            break;
        }
    }
    names.sort();
    names.dedup();
    names.truncate(250);
    Ok(names)
}

pub(crate) fn valid_tool(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_./".contains(&byte))
}

trait Connection {
    fn request(&mut self, method: &str, args: Value) -> Result<Value, String>;
    fn notify(&mut self, method: &str) -> Result<(), String>;
    fn set_version(&mut self, _: &str) {}
}

fn result(reply: Value, id: u64) -> Result<Option<Value>, String> {
    if reply["id"].as_u64() != Some(id) || reply["jsonrpc"].as_str() != Some("2.0") {
        return Ok(None);
    }
    if let Some(code) = reply["error"]["code"].as_i64() {
        return Err(format!("The MCP server rejected the request ({code})."));
    }
    Ok(reply.get("result").cloned())
}
