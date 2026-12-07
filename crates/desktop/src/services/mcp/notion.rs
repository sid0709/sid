//! A Notion integration scoped to the pages shared with its official API token.
use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::ToolDetails;
use crate::services::http::{agent, json_body, network};

const API: &str = "https://api.notion.com/v1";
const VERSION: &str = "2026-12-01";

pub(super) fn valid_token(token: &str) -> bool {
    (token.starts_with("ntn_") || token.starts_with("secret_"))
        && token.len() <= 1024
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

pub(super) fn verify(token: &str) -> Result<(), String> {
    request(token, "GET", "/users/me", None).map(|_| ())
}

fn details(description: &str, properties: Value, required: &[&str]) -> ToolDetails {
    ToolDetails {
        description: description.to_owned(),
        input_schema: Some(json!({
            "type":"object", "properties": properties, "required": required, "additionalProperties": false
        })),
    }
}

pub(super) fn catalog() -> BTreeMap<String, ToolDetails> {
    let string = json!({"type":"string"});
    [
        ("notion_search", details("Find shared Notion pages and data sources by title. Pass a returned next_cursor to continue.",
            json!({"query":string,"cursor":string}), &["query"])),
        ("notion_page", details("Read properties or markdown of a shared Notion page. Properties include database fields, while markdown includes the body and child-page links.",
            json!({"page_id":string,"view":{"enum":["properties","markdown"]}}), &["page_id","view"])),
        ("notion_query", details("Read shared Notion data source rows. Use an optional Notion filter and pagination cursor.",
            json!({"data_source_id":string,"filter":{"type":"object"},"cursor":string}), &["data_source_id"])),
        ("notion_create_page", details("Create a titled child of the specified shared page, with its full markdown body in one request. Use a pipe table for tabular data. Returns the page URL and readback.",
            json!({"parent_page_id":string,"title":string,"markdown":string}), &["parent_page_id","title","markdown"])),
        ("notion_insert", details("Insert a markdown section at the start or end of an identified shared page. Returns Notion's readback. After an uncertain outcome read the page before retrying.",
            json!({"page_id":string,"markdown":string,"position":{"enum":["start","end"]}}), &["page_id","markdown","position"])),
    ].into_iter().map(|(name, details)| (name.to_owned(), details)).collect()
}

pub(super) fn call(token: &str, tool: &str, args: &Value) -> Result<Value, String> {
    let (method, path, body) = operation(tool, args)?;
    let response = request(token, method, &path, body.as_ref())?;
    let result = if tool == "notion_create_page" {
        let readback = page_id(&response, "id").and_then(|id| {
            request(
                token,
                "GET",
                &format!("/pages/{id}/markdown?markdown_version=v2"),
                None,
            )
        });
        match readback {
            Ok(content) => json!({"page":response,"readback":content}),
            Err(error) => json!({"page":response,"readback_error":error}),
        }
    } else {
        response
    };
    Ok(json!({"structuredContent":result}))
}

fn operation(tool: &str, args: &Value) -> Result<(&'static str, String, Option<Value>), String> {
    match tool {
        "notion_search" => {
            let query = required_text(args, "query", 500)?;
            let mut body = json!({"query":query,"page_size":25});
            cursor(args, &mut body)?;
            Ok(("POST", "/search".into(), Some(body)))
        }
        "notion_page" => {
            let id = page_id(args, "page_id")?;
            let suffix = match args["view"].as_str() {
                Some("properties") => "",
                Some("markdown") => "/markdown?markdown_version=v2",
                _ => return Err("Choose properties or markdown for the page view.".into()),
            };
            Ok(("GET", format!("/pages/{id}{suffix}"), None))
        }
        "notion_query" => {
            let id = page_id(args, "data_source_id")?;
            let mut body = json!({"page_size":25});
            if let Some(filter) = args.get("filter") {
                if !filter.is_object() {
                    return Err("The data source filter must be an object.".into());
                }
                body["filter"] = filter.clone();
            }
            cursor(args, &mut body)?;
            Ok(("POST", format!("/data_sources/{id}/query"), Some(body)))
        }
        "notion_create_page" => {
            let parent = page_id(args, "parent_page_id")?;
            let title = required_text(args, "title", 2000)?;
            let markdown = required_text(args, "markdown", 48_000)?;
            let body = json!({
                "parent":{"type":"page_id","page_id":parent},
                "properties":{"title":{"type":"title","title":[{"type":"text","text":{"content":title}}]}},
                "markdown_version":"v2","markdown":markdown
            });
            Ok(("POST", "/pages".into(), Some(body)))
        }
        "notion_insert" => {
            let id = page_id(args, "page_id")?;
            let markdown = required_text(args, "markdown", 48_000)?;
            let position = args["position"]
                .as_str()
                .filter(|position| matches!(*position, "start" | "end"))
                .ok_or("Choose start or end for the insertion position.")?;
            let body = json!({
                "markdown_version":"v2","type":"insert_content",
                "insert_content":{"content":markdown,"position":{"type":position}}
            });
            Ok(("PATCH", format!("/pages/{id}/markdown"), Some(body)))
        }
        _ => Err("This Notion tool is unavailable.".into()),
    }
}

fn request(token: &str, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
    let api = agent();
    let endpoint = format!("{API}{path}");
    let auth = zeroize::Zeroizing::new(format!("Bearer {token}"));
    let mut response = match (method, body) {
        ("GET", None) => api.get(&endpoint).header("Authorization", auth.as_str())
            .header("Notion-Version", VERSION).call(),
        ("POST", Some(body)) => api.post(&endpoint).header("Authorization", auth.as_str())
            .header("Notion-Version", VERSION).header("Content-Type", "application/json")
            .send(body.to_string().as_bytes()),
        ("PATCH", Some(body)) => api.patch(&endpoint).header("Authorization", auth.as_str())
            .header("Notion-Version", VERSION).header("Content-Type", "application/json")
            .send(body.to_string().as_bytes()),
        _ => return Err("Invalid Notion request.".into()),
    }.map_err(|error| {
        let message = network(error);
        if matches!((method, path), ("POST", "/pages") | ("PATCH", _)) {
            format!("{message} Read the destination to check whether the write took effect before retrying.")
        } else {
            message
        }
    })?;
    if !response.status().is_success() {
        return Err(format!(
            "Notion returned HTTP {}.",
            response.status().as_u16()
        ));
    }
    json_body(&mut response, 2 * 1024 * 1024)
}

fn page_id<'a>(args: &'a Value, field: &str) -> Result<&'a str, String> {
    let id = required_text(args, field, 36)?;
    let valid = match id.len() {
        32 => id.bytes().all(|byte| byte.is_ascii_hexdigit()),
        36 => id.bytes().enumerate().all(|(index, byte)| {
            if matches!(index, 8 | 13 | 18 | 23) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        }),
        _ => false,
    };
    valid
        .then_some(id)
        .ok_or_else(|| format!("Provide a Notion ID for {field}."))
}

fn required_text<'a>(args: &'a Value, field: &str, max: usize) -> Result<&'a str, String> {
    args[field]
        .as_str()
        .filter(|text| !text.trim().is_empty() && text.len() <= max)
        .ok_or_else(|| format!("Provide a nonempty {field} of at most {max} bytes."))
}

fn cursor(args: &Value, body: &mut Value) -> Result<(), String> {
    if args.get("cursor").is_some() {
        body["start_cursor"] = json!(required_text(args, "cursor", 500)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_target_a_specific_page_and_never_overwrite_existing_content() {
        let id = "01234567-0123-0123-0123-0123456789ab";
        let (method, path, body) = operation(
            "notion_create_page",
            &json!({"parent_page_id":id,"title":"Findings","markdown":"| Item | Value |\n|---|---|\n| A | B |"}),
        ).unwrap();
        assert_eq!((method, path.as_str()), ("POST", "/pages"));
        assert_eq!(body.unwrap()["parent"]["page_id"], id);
        let (_, _, body) = operation(
            "notion_insert",
            &json!({"page_id":id,"markdown":"Summary","position":"start"}),
        )
        .unwrap();
        assert_eq!(body.unwrap()["insert_content"]["position"]["type"], "start");
        assert!(
            operation(
                "notion_page",
                &json!({"page_id":"../users/me","view":"properties"})
            )
            .is_err()
        );
        assert!(!valid_token("browser-cookie"));
    }
}
