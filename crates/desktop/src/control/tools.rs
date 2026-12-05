//! The tools `sid mcp` offers, named as sid-browser's (`sid_open`, `sid_map`, `sid_click`…),
//! carried out through the same session as the `sid` command, kept in memory. The connection
//! to Sid is made at the first call, so the person is asked when the app first uses Sid.

use std::{
    io::{self, BufReader},
    path::PathBuf,
    time::Duration,
};

use serde_json::{Value, json};

use super::{
    mcp::{self, Calls, Tool},
    session::{Session, Target},
};

fn object(properties: Value, required: &[&str]) -> Value {
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

const ELEMENT: &str = "A number from the last sid_map or sid_find, the element's name, or a CSS selector when css is true.";

pub(crate) const TOOLS: &[Tool] = &[
    Tool {
        name: "sid_open",
        description: "Opens a web address in this session's tab of Sid (a new tab the first time, in the \"sid\" group, or when new_tab is true).",
        read_only: false,
        schema: || {
            object(
                json!({ "url": { "type": "string" }, "new_tab": { "type": "boolean" } }),
                &["url"],
            )
        },
    },
    Tool {
        name: "sid_tabs",
        description: "Lists the tabs of Sid's regular windows: number, title, address, and which is this session's.",
        read_only: true,
        schema: || object(json!({}), &[]),
    },
    Tool {
        name: "sid_tab_use",
        description: "Makes a tab this session's and shows it: its number from sid_tabs.",
        read_only: false,
        schema: || object(json!({ "tab": { "type": "string" } }), &["tab"]),
    },
    Tool {
        name: "sid_tab_close",
        description: "Closes a tab: its number from sid_tabs, or this session's tab when none is given.",
        read_only: false,
        schema: || object(json!({ "tab": { "type": "string" } }), &[]),
    },
    Tool {
        name: "sid_map",
        description: "Numbers the page's controls (links, buttons, fields) on screen, or all of them, for the other tools to name.",
        read_only: true,
        schema: || object(json!({ "all": { "type": "boolean" } }), &[]),
    },
    Tool {
        name: "sid_find",
        description: "Numbers the controls and headings whose name holds the text.",
        read_only: true,
        schema: || object(json!({ "text": { "type": "string" } }), &["text"]),
    },
    Tool {
        name: "sid_read",
        description: "Reads the page's title, address and text, or one element's text.",
        read_only: true,
        schema: || {
            object(
                json!({ "element": { "type": "string", "description": ELEMENT }, "css": { "type": "boolean" } }),
                &[],
            )
        },
    },
    Tool {
        name: "sid_click",
        description: "Clicks an element as a person would.",
        read_only: false,
        schema: || {
            object(
                json!({
                    "element": { "type": "string", "description": ELEMENT }, "css": { "type": "boolean" },
                    "double": { "type": "boolean" }, "right": { "type": "boolean" }
                }),
                &["element"],
            )
        },
    },
    Tool {
        name: "sid_fill",
        description: "Fills a field with text, replacing what it held, and presses Enter when submit is true.",
        read_only: false,
        schema: || {
            object(
                json!({
                    "element": { "type": "string", "description": ELEMENT }, "css": { "type": "boolean" },
                    "text": { "type": "string" }, "submit": { "type": "boolean" }
                }),
                &["element", "text"],
            )
        },
    },
    Tool {
        name: "sid_select",
        description: "Chooses an option of a list by its text.",
        read_only: false,
        schema: || {
            object(
                json!({
                    "element": { "type": "string", "description": ELEMENT }, "css": { "type": "boolean" },
                    "option": { "type": "string" }
                }),
                &["element", "option"],
            )
        },
    },
    Tool {
        name: "sid_check",
        description: "Checks a box (or unchecks it when checked is false).",
        read_only: false,
        schema: || {
            object(
                json!({
                    "element": { "type": "string", "description": ELEMENT }, "css": { "type": "boolean" },
                    "checked": { "type": "boolean" }
                }),
                &["element"],
            )
        },
    },
    Tool {
        name: "sid_type",
        description: "Types text where the page has the keyboard.",
        read_only: false,
        schema: || object(json!({ "text": { "type": "string" } }), &["text"]),
    },
    Tool {
        name: "sid_press",
        description: "Presses keys, as Enter, Tab, Escape or cmd+a, separated by spaces.",
        read_only: false,
        schema: || object(json!({ "keys": { "type": "string" } }), &["keys"]),
    },
    Tool {
        name: "sid_scroll",
        description: "Scrolls the page down, up, to the top or to the bottom.",
        read_only: false,
        schema: || {
            object(
                json!({ "way": { "type": "string", "enum": ["down", "up", "top", "bottom"] } }),
                &[],
            )
        },
    },
    Tool {
        name: "sid_wait",
        description: "Waits until the page shows the text, or its address holds url (30 seconds unless given).",
        read_only: true,
        schema: || {
            object(
                json!({
                    "text": { "type": "string" }, "url": { "type": "string" }, "seconds": { "type": "number" }
                }),
                &[],
            )
        },
    },
    Tool {
        name: "sid_back",
        description: "Goes back a page in this session's tab.",
        read_only: false,
        schema: || object(json!({}), &[]),
    },
    Tool {
        name: "sid_forward",
        description: "Goes forward a page in this session's tab.",
        read_only: false,
        schema: || object(json!({}), &[]),
    },
    Tool {
        name: "sid_reload",
        description: "Reloads this session's tab.",
        read_only: false,
        schema: || object(json!({}), &[]),
    },
    Tool {
        name: "sid_shot",
        description: "A picture of the page as it shows, or the whole page when full is true.",
        read_only: true,
        schema: || object(json!({ "full": { "type": "boolean" } }), &[]),
    },
];

struct Sid(Session);

fn text(value: &Value) -> Vec<Value> {
    vec![json!({ "type": "text", "text": value.to_string() })]
}

fn string<'a>(arguments: &'a Value, key: &str) -> Result<&'a str, String> {
    arguments[key]
        .as_str()
        .ok_or_else(|| format!("Give {key}."))
}

impl Calls for Sid {
    fn call(&mut self, tool: &str, arguments: &Value) -> Result<Vec<Value>, String> {
        let session = &mut self.0;
        let css = arguments["css"] == true;
        let element = |session: &mut Session| -> Result<String, String> {
            let word = string(arguments, "element")?;
            session
                .selector(&Target::parse(word, css), None)
                .map_err(|failure| failure.message)
        };
        let fail = |failure: super::session::Failure| match failure.hint {
            Some(hint) => format!("{} {hint}", failure.message),
            None => failure.message,
        };
        let answer = match tool {
            "sid_open" => session.open(string(arguments, "url")?, arguments["new_tab"] == true),
            "sid_tabs" => session.tabs(),
            "sid_tab_use" => session.use_tab(string(arguments, "tab")?),
            "sid_tab_close" => session.close_tab(arguments["tab"].as_str()),
            "sid_map" => session
                .map(arguments["all"] == true, None)
                .map(|map| json!(map)),
            "sid_find" => session
                .find(string(arguments, "text")?, None)
                .map(|map| json!(map)),
            "sid_read" => {
                let selector = match arguments["element"].as_str() {
                    Some(_) => Some(element(session)?),
                    None => None,
                };
                session.page("read", json!({ "selector": selector }), None)
            }
            "sid_click" => {
                let selector = element(session)?;
                session.page(
                    "click",
                    json!({ "selector": selector, "double": arguments["double"] == true, "right": arguments["right"] == true }),
                    None,
                )
            }
            "sid_fill" => {
                let selector = element(session)?;
                session.page(
                    "fill",
                    json!({ "selector": selector, "text": string(arguments, "text")?, "submit": arguments["submit"] == true }),
                    None,
                )
            }
            "sid_select" => {
                let selector = element(session)?;
                session.page(
                    "select",
                    json!({ "selector": selector, "option": string(arguments, "option")? }),
                    None,
                )
            }
            "sid_check" => {
                let selector = element(session)?;
                session.page(
                    "check",
                    json!({ "selector": selector, "checked": arguments["checked"] != false }),
                    None,
                )
            }
            "sid_type" => session.page("type", json!({ "text": string(arguments, "text")? }), None),
            "sid_press" => {
                session.page("press", json!({ "keys": string(arguments, "keys")? }), None)
            }
            "sid_scroll" => session.page(
                "scroll",
                json!({ "way": arguments["way"].as_str().unwrap_or("down") }),
                None,
            ),
            "sid_wait" => {
                let seconds = arguments["seconds"]
                    .as_f64()
                    .unwrap_or(30.)
                    .clamp(0.1, 600.);
                session.wait(
                    arguments["text"].as_str(),
                    arguments["url"].as_str(),
                    Duration::from_secs_f64(seconds),
                    None,
                )
            }
            "sid_back" => session.page("back", json!({}), None),
            "sid_forward" => session.page("forward", json!({}), None),
            "sid_reload" => session.page("reload", json!({}), None),
            "sid_shot" => {
                let answer = session
                    .page("shot", json!({ "full": arguments["full"] == true }), None)
                    .map_err(fail)?;
                let data = answer["png"].as_str().ok_or("Sid sent no picture.")?;
                return Ok(vec![
                    json!({ "type": "image", "data": data, "mimeType": "image/png" }),
                ]);
            }
            other => return Err(format!("Unknown tool: {other}")),
        };
        answer.map(|value| text(&value)).map_err(fail)
    }
}

/// Serves MCP on standard input and output; its exit code.
pub(crate) fn serve_mcp(socket: PathBuf) -> u8 {
    let mut sid = Sid(Session::new(socket, None, "mcp"));
    let stdin = io::stdin();
    let mut input = BufReader::new(stdin.lock());
    let mut output = io::stdout().lock();
    match mcp::serve(TOOLS, &mut sid, &mut input, &mut output) {
        Ok(()) => 0,
        Err(error) => {
            eprintln!("sid mcp: {error}");
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_a_closed_schema_and_its_own_name() {
        let mut names: Vec<_> = TOOLS.iter().map(|tool| tool.name).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), TOOLS.len());
        for tool in TOOLS {
            let schema = (tool.schema)();
            assert_eq!(schema["additionalProperties"], false, "{}", tool.name);
            for required in schema["required"].as_array().unwrap() {
                assert!(
                    schema["properties"]
                        .get(required.as_str().unwrap())
                        .is_some(),
                    "{}",
                    tool.name
                );
            }
        }
    }

    #[test]
    fn a_tool_call_without_sid_running_tells_the_model_why() {
        let folder = tempfile::tempdir().unwrap();
        let mut sid = Sid(Session::new(
            folder.path().join("control.sock"),
            None,
            "mcp",
        ));
        let error = sid.call("sid_tabs", &json!({})).unwrap_err();
        assert!(error.starts_with("Sid is not running"), "{error}");
        assert!(
            sid.call("sid_open", &json!({}))
                .unwrap_err()
                .starts_with("Give url")
        );
    }
}
