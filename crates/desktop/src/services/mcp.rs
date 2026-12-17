mod http;
pub(crate) mod oauth;
mod stdio;

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use zeroize::Zeroize as _;

const VERSIONS: &[&str] = &["2025-11-25", "2025-06-18", "2025-03-26"];

#[derive(Deserialize, Serialize)]
pub(crate) struct Server {
    pub(crate) name: String,
    pub(crate) enabled: bool,
    pub(crate) tools: Vec<String>,
    #[serde(default)]
    pub(crate) tool_details: BTreeMap<String, ToolDetails>,
    transport: Transport,
    /// The sign-in's tokens changed since the server was read: its record is saved again.
    #[serde(skip)]
    pub(crate) renewed: bool,
}

#[derive(Clone, Deserialize, Serialize)]
pub(crate) struct ToolDetails {
    pub(crate) description: String,
    pub(crate) input_schema: Option<Value>,
    /// What the server says of the tool (MCP's `annotations`): it only reads, or it may destroy
    /// something. Hints of the server's, for the harness to weigh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) read_only: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) destructive: Option<bool>,
}

#[derive(Deserialize, Serialize)]
enum Transport {
    Http {
        endpoint: String,
        /// A key the person gave, or the access token of a sign-in.
        token: String,
        /// The sign-in the token came from, which renews it (`oauth.rs`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        grant: Option<oauth::Grant>,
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
                    grant: None,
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
            tool_details: BTreeMap::new(),
            transport,
            renewed: false,
        })
    }

    pub(crate) fn status(&self) -> String {
        let transport = match self.transport {
            Transport::Http { grant: Some(_), .. } => "HTTP · Signed in",
            Transport::Http { .. } => "HTTP",
            Transport::Stdio { .. } => "Local program",
        };
        format!(
            "{transport} · {}",
            if self.enabled { "Enabled" } else { "Disabled" }
        )
    }

    pub(crate) fn refresh(&mut self) -> Result<(), String> {
        let tools = self.signed(|server| {
            let mut session = server.session()?;
            tool_catalog(&mut *session)
        })?;
        self.tools = tools.keys().cloned().collect();
        self.tool_details = tools;
        Ok(())
    }

    /// Calls a tool; with a sign-in, its access token is renewed first when it runs out, and once
    /// more when the server turns it away. `renewed` says whether the server's record changed.
    pub(crate) fn call(&mut self, tool: &str, arguments: Value) -> Result<Value, String> {
        if !self.enabled || !self.tools.iter().any(|name| name == tool) || !arguments.is_object() {
            return Err(
                "Select a tool from an enabled server and provide an object of arguments.".into(),
            );
        }
        self.signed(|server| {
            let mut connection = server.session()?;
            if !tool_catalog(&mut *connection)?.contains_key(tool) {
                return Err("The server no longer provides this tool.".into());
            }
            connection.request(
                "tools/call",
                json!({"name": tool, "arguments": arguments.clone()}),
            )
        })
    }

    /// The server's address, for a server reached over HTTP.
    pub(crate) fn endpoint(&self) -> Option<&str> {
        match &self.transport {
            Transport::Http { endpoint, .. } => Some(endpoint),
            Transport::Stdio { .. } => None,
        }
    }

    /// Whether the server was added with neither a key nor a sign-in: it may want one.
    pub(crate) fn has_no_token(&self) -> bool {
        matches!(&self.transport, Transport::Http { token, grant: None, .. } if token.is_empty())
    }

    /// Keeps a sign-in's grant and access token with the server.
    pub(crate) fn sign_in(&mut self, granted: oauth::Grant, access: &str) {
        if let Transport::Http { token, grant, .. } = &mut self.transport {
            token.zeroize();
            *token = access.to_owned();
            *grant = Some(granted);
            self.renewed = true;
        }
    }

    /// Takes the sign-in back at the server, where it offers that.
    pub(crate) fn sign_out(&self) {
        if let Transport::Http {
            token,
            grant: Some(grant),
            ..
        } = &self.transport
        {
            grant.revoke(token);
        }
    }

    /// Runs `work` with a fresh access token: renewed first when it runs out, and once more when
    /// the server answers 401.
    fn signed<T>(&mut self, work: impl Fn(&Self) -> Result<T, String>) -> Result<T, String> {
        if self.grant().is_some_and(oauth::Grant::expired) {
            self.renew()?;
        }
        match work(self) {
            Err(error) if error == http::UNAUTHORIZED && self.grant().is_some() => {
                self.renew()?;
                work(self)
            }
            other => other,
        }
    }

    fn grant(&self) -> Option<&oauth::Grant> {
        match &self.transport {
            Transport::Http { grant, .. } => grant.as_ref(),
            Transport::Stdio { .. } => None,
        }
    }

    fn renew(&mut self) -> Result<(), String> {
        let Transport::Http {
            token,
            grant: Some(grant),
            ..
        } = &mut self.transport
        else {
            return Ok(());
        };
        let access = grant.renew()?;
        token.zeroize();
        *token = access.to_string();
        self.renewed = true;
        Ok(())
    }

    fn session(&self) -> Result<Box<dyn Connection + '_>, String> {
        let mut connection: Box<dyn Connection> = match &self.transport {
            Transport::Http {
                endpoint, token, ..
            } => Box::new(http::Http::new(endpoint, token)),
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

fn tool_catalog(connection: &mut dyn Connection) -> Result<BTreeMap<String, ToolDetails>, String> {
    let mut cursor = None;
    let mut catalog = BTreeMap::new();
    for _ in 0..8 {
        let args = cursor.map_or_else(|| json!({}), |cursor| json!({"cursor": cursor}));
        let list = connection.request("tools/list", args)?;
        let tools = list["tools"]
            .as_array()
            .ok_or("The server returned an invalid tool list.")?;
        let named_tools = tools.iter().filter_map(|tool| {
            let name = tool["name"].as_str().filter(|name| valid_tool(name))?;
            Some((name, tool))
        });
        for (name, tool) in named_tools.take(250) {
            let description = tool["description"]
                .as_str()
                .unwrap_or_default()
                .chars()
                .take(600)
                .collect();
            let input_schema = tool
                .get("inputSchema")
                .filter(|schema| schema.is_object() && schema.to_string().len() <= 2048)
                .cloned();
            let hint = |key: &str| tool["annotations"][key].as_bool();
            catalog.insert(
                name.to_owned(),
                ToolDetails {
                    description,
                    input_schema,
                    read_only: hint("readOnlyHint"),
                    destructive: hint("destructiveHint"),
                },
            );
        }
        cursor = list["nextCursor"].as_str().map(str::to_owned);
        if cursor.is_none() || catalog.len() >= 250 {
            break;
        }
    }
    Ok(catalog.into_iter().take(250).collect())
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

#[cfg(test)]
mod tests {
    use super::*;

    struct ToolList;

    impl Connection for ToolList {
        fn request(&mut self, method: &str, args: Value) -> Result<Value, String> {
            assert_eq!(method, "tools/list");
            if args.is_null() || args.get("cursor").is_none() {
                Ok(json!({
                    "tools": [
                        {"name": "read-events", "description": "Read events", "inputSchema": {"type": "object"}, "annotations": {"readOnlyHint": true}},
                        {"name": "invalid name"}
                    ],
                    "nextCursor": "next"
                }))
            } else {
                assert_eq!(args["cursor"], "next");
                Ok(json!({"tools": [{"name": "get-date"}]}))
            }
        }

        fn notify(&mut self, _: &str) -> Result<(), String> {
            Ok(())
        }
    }

    #[test]
    fn the_catalog_keeps_descriptions_and_schemas_across_pages() {
        let catalog = tool_catalog(&mut ToolList).unwrap();
        assert_eq!(
            catalog.keys().map(String::as_str).collect::<Vec<_>>(),
            ["get-date", "read-events"]
        );
        assert_eq!(catalog["read-events"].description, "Read events");
        assert_eq!(
            catalog["read-events"].input_schema,
            Some(json!({"type": "object"}))
        );
        assert_eq!(catalog["read-events"].read_only, Some(true));
        assert_eq!(catalog["get-date"].read_only, None, "no hint is no word");
        assert_eq!(catalog["get-date"].destructive, None);
    }

    #[test]
    fn a_saved_server_with_only_legacy_tool_names_still_loads() {
        let server: Server = serde_json::from_value(json!({
            "name": "Local",
            "enabled": true,
            "tools": ["read-events"],
            "transport": {"Stdio": {"program": "/usr/bin/true", "arguments": []}}
        }))
        .unwrap();
        assert_eq!(server.tools, ["read-events"]);
        assert!(server.tool_details.is_empty());
    }
}
