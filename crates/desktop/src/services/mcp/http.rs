use serde_json::{Value, json};

use super::{Connection, result};

/// What a request says when the server turned its token away (`services::http::network` for a 401).
pub(super) const UNAUTHORIZED: &str = "The service returned HTTP 401.";

pub(super) struct Http<'a> {
    endpoint: &'a str,
    token: &'a str,
    version: String,
    session: Option<String>,
    agent: ureq::Agent,
    next: u64,
}

impl<'a> Http<'a> {
    pub(super) fn new(endpoint: &'a str, token: &'a str) -> Self {
        let agent = if endpoint.starts_with("http://") {
            ureq::Agent::config_builder()
                .timeout_global(Some(std::time::Duration::from_secs(15)))
                .max_redirects(0)
                .proxy(None)
                .build()
                .into()
        } else {
            crate::services::http::agent()
        };
        Self {
            endpoint,
            token,
            version: String::new(),
            session: None,
            agent,
            next: 1,
        }
    }

    fn send(&mut self, body: Value, id: Option<u64>) -> Result<Value, String> {
        let mut request = self
            .agent
            .post(self.endpoint)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json, text/event-stream");
        if !self.token.is_empty() {
            request = request.header("Authorization", &format!("Bearer {}", self.token));
        }
        if !self.version.is_empty() {
            request = request.header("MCP-Protocol-Version", &self.version);
        }
        if let Some(session) = &self.session {
            request = request.header("Mcp-Session-Id", session);
        }
        let mut response = request
            .send(body.to_string().as_bytes())
            .map_err(crate::services::http::network)?;
        if body["method"] == "initialize" {
            self.session = response
                .headers()
                .get("Mcp-Session-Id")
                .and_then(|value| value.to_str().ok())
                .filter(|value| {
                    !value.is_empty()
                        && value.len() <= 1024
                        && value.bytes().all(|b| b.is_ascii_graphic())
                })
                .map(str::to_owned);
        }
        let Some(id) = id else {
            return Ok(Value::Null);
        };
        let mime = response
            .headers()
            .get("Content-Type")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("");
        if mime.starts_with("text/event-stream") {
            let stream = response
                .body_mut()
                .with_config()
                .limit(2 * 1024 * 1024)
                .reader();
            return event_result(std::io::BufReader::new(stream), id);
        }
        let reply = crate::services::http::json_body(&mut response, 2 * 1024 * 1024)?;
        result(reply, id)?.ok_or_else(|| "The response did not match the MCP request.".into())
    }
}

impl Connection for Http<'_> {
    fn request(&mut self, method: &str, args: Value) -> Result<Value, String> {
        let id = self.next;
        self.next += 1;
        self.send(
            json!({"jsonrpc":"2.0", "method":method, "id":id, "params":args}),
            Some(id),
        )
    }

    fn notify(&mut self, method: &str) -> Result<(), String> {
        self.send(json!({"jsonrpc":"2.0", "method":method}), None)
            .map(|_| ())
    }

    fn set_version(&mut self, version: &str) {
        self.version = version.into();
    }
}

fn event_result(mut stream: impl std::io::BufRead, id: u64) -> Result<Value, String> {
    let mut line = String::new();
    let mut payload = String::new();
    loop {
        line.clear();
        if stream
            .read_line(&mut line)
            .map_err(|_| "Could not read the MCP event stream.")?
            == 0
        {
            break;
        }
        let line = line.trim_end_matches(['\r', '\n']);
        if let Some(data) = line.strip_prefix("data:") {
            if !payload.is_empty() {
                payload.push('\n');
            }
            payload.push_str(data.strip_prefix(' ').unwrap_or(data));
        } else if line.is_empty() && !payload.is_empty() {
            let event = serde_json::from_str(&payload)
                .map_err(|_| "The MCP event stream contained invalid JSON.")?;
            payload.clear();
            if let Some(reply) = result(event, id)? {
                return Ok(reply);
            }
        }
    }
    Err("The MCP event stream closed before the response.".into())
}
