//! `sid mcp`: a Model Context Protocol server on standard input and output (one JSON-RPC 2.0
//! message per line). An MCP host such as Claude starts it; each tool call goes to the running
//! Sid over the control socket, where the person allowed the host first.

use std::io::{self, BufRead, Write};

use serde_json::{Value, json};

use super::protocol;

/// The MCP revision this server speaks; it answers a host's with its own.
const PROTOCOL: &str = "2025-06-18";

/// A tool the server offers.
pub(crate) struct Tool {
    pub name: &'static str,
    pub description: &'static str,
    /// Whether it only looks, changing nothing.
    pub read_only: bool,
    /// The JSON Schema of its arguments.
    pub schema: fn() -> Value,
}

/// What carries out tool calls: the running Sid, or a stand-in in tests.
pub(crate) trait Calls {
    /// Calls `tool` with `arguments`; the content of the answer, or why it failed.
    fn call(&mut self, tool: &str, arguments: &Value) -> Result<Vec<Value>, String>;
}

/// Serves MCP until the host closes standard input.
pub(crate) fn serve(
    tools: &[Tool],
    calls: &mut dyn Calls,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> io::Result<()> {
    while let Some(line) = protocol::read_line(input)? {
        if line.trim().is_empty() {
            continue;
        }
        let answer = match serde_json::from_str::<Value>(&line) {
            Ok(message) => handle(tools, calls, &message),
            Err(error) => Some(failure(
                Value::Null,
                -32700,
                &format!("Parse error: {error}"),
            )),
        };
        if let Some(answer) = answer {
            protocol::write(output, &answer)?;
        }
    }
    Ok(())
}

/// The answer to one message; notifications get none.
fn handle(tools: &[Tool], calls: &mut dyn Calls, message: &Value) -> Option<Value> {
    let id = message.get("id").cloned();
    let method = message["method"].as_str().unwrap_or_default();
    let id = id?;
    Some(match method {
        "initialize" => success(
            id,
            json!({
                "protocolVersion": PROTOCOL,
                "capabilities": { "tools": {} },
                "serverInfo": { "name": "sid", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Sid is the person's web browser. Its tools list, open and close tabs and read, look at and use pages in Sid's regular windows. The person allowed this app in Sid and can stop it there at any time."
            }),
        ),
        "ping" => success(id, json!({})),
        "tools/list" => success(
            id,
            json!({
                "tools": tools
                    .iter()
                    .map(|tool| json!({
                        "name": tool.name,
                        "description": tool.description,
                        "inputSchema": (tool.schema)(),
                        "annotations": { "readOnlyHint": tool.read_only, "openWorldHint": true },
                    }))
                    .collect::<Vec<_>>()
            }),
        ),
        "tools/call" => {
            let name = message["params"]["name"].as_str().unwrap_or_default();
            if !tools.iter().any(|tool| tool.name == name) {
                return Some(failure(id, -32602, &format!("Unknown tool: {name}")));
            }
            let arguments = message["params"]
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            match calls.call(name, &arguments) {
                Ok(content) => success(id, json!({ "content": content, "isError": false })),
                // A tool's own failure is told to the model, not as a protocol error.
                Err(error) => success(
                    id,
                    json!({ "content": [{ "type": "text", "text": error }], "isError": true }),
                ),
            }
        }
        _ => failure(id, -32601, &format!("Method not found: {method}")),
    })
}

fn success(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn failure(id: Value, code: i32, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    struct Echo(Vec<String>);

    impl Calls for Echo {
        fn call(&mut self, tool: &str, arguments: &Value) -> Result<Vec<Value>, String> {
            self.0.push(tool.to_owned());
            if arguments["fail"] == true {
                return Err("Sid is not running.".into());
            }
            Ok(vec![
                json!({ "type": "text", "text": format!("{tool} done") }),
            ])
        }
    }

    const TOOLS: &[Tool] = &[Tool {
        name: "list_tabs",
        description: "Lists the tabs.",
        read_only: true,
        schema: || json!({ "type": "object", "properties": {} }),
    }];

    fn run(lines: &str) -> (Vec<Value>, Vec<String>) {
        let mut echo = Echo(Vec::new());
        let mut output = Vec::new();
        serve(
            TOOLS,
            &mut echo,
            &mut Cursor::new(lines.as_bytes().to_vec()),
            &mut output,
        )
        .unwrap();
        let answers = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        (answers, echo.0)
    }

    #[test]
    fn a_host_starts_lists_and_calls_tools() {
        let (answers, called) = run(concat!(
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"list_tabs","arguments":{}}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"list_tabs","arguments":{"fail":true}}}"#,
            "\n",
            r#"{"jsonrpc":"2.0","id":5,"method":"tools/call","params":{"name":"delete_disk"}}"#,
            "\n",
        ));
        // The notification gets no answer.
        assert_eq!(answers.len(), 5);
        assert_eq!(answers[0]["result"]["protocolVersion"], PROTOCOL);
        assert_eq!(answers[1]["result"]["tools"][0]["name"], "list_tabs");
        assert_eq!(answers[2]["result"]["content"][0]["text"], "list_tabs done");
        assert_eq!(answers[3]["result"]["isError"], true);
        assert_eq!(answers[4]["error"]["code"], -32602);
        assert_eq!(called, ["list_tabs", "list_tabs"]);
    }

    #[test]
    fn broken_lines_and_unknown_methods_are_answered() {
        let (answers, _) =
            run("not json\n{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"resources/list\"}\n");
        assert_eq!(answers[0]["error"]["code"], -32700);
        assert_eq!(answers[1]["error"]["code"], -32601);
    }
}
