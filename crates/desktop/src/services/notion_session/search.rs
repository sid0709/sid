//! `notion_search`: pages of the signed-in user's spaces, found by title and content.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::{
    api::{Fetcher, get_spaces_body, missing, search_body},
    args::{optional_text, page_url},
    records::{Records, block_type, unwrap_record},
    richtext::display_title,
    time::iso,
};

const MAX_SPACES: usize = 3;
const MAX_RESULTS: usize = 20;

struct Space {
    id: String,
    name: String,
}

pub(super) fn run(fetcher: &Fetcher<'_>, args: &Value) -> Result<Value, String> {
    let query = optional_text(args, "query", 500)?.unwrap_or("").trim();
    // A search is not paged, so a cursor has nothing to continue. It is taken, not refused, so
    // that a caller that passes one back is not stopped.
    optional_text(args, "cursor", 500)?;
    let response = fetcher.post("getSpaces", &get_spaces_body())?;
    let spaces = spaces_of(&response);
    if spaces.is_empty() {
        return Err(missing("getSpaces", "any space", &response));
    }
    let mut results: Vec<Value> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut warnings = Vec::new();
    let mut last_error = String::new();
    let mut asked = 0;
    for space in spaces.iter().take(MAX_SPACES) {
        if results.len() >= MAX_RESULTS {
            break;
        }
        asked += 1;
        match search_space(fetcher, query, space) {
            Ok(found) => {
                for item in found {
                    let fresh = seen.insert(item["id"].as_str().unwrap_or_default().to_owned());
                    if fresh && results.len() < MAX_RESULTS {
                        results.push(item);
                    }
                }
            }
            Err(error) => {
                warnings.push(format!("{}: {error}", space.name));
                last_error = error;
            }
        }
    }
    if warnings.len() == asked {
        return Err(last_error);
    }
    let listed: Vec<Value> = spaces
        .iter()
        .map(|space| json!({ "id": space.id, "name": space.name }))
        .collect();
    let mut out = json!({ "results": results, "spaces": listed, "next_cursor": null });
    if !warnings.is_empty() {
        out["warnings"] = json!(warnings);
    }
    Ok(out)
}

/// The spaces of a `getSpaces` answer: keyed by user id, each user holding a `space` table whose
/// records are in the older or the newer envelope.
fn spaces_of(response: &Value) -> Vec<Space> {
    let mut found: Vec<Space> = Vec::new();
    let mut add = |table: &Value| {
        let Some(table) = table.as_object() else {
            return;
        };
        for (key, record) in table {
            let value = unwrap_record(record);
            let id = value.and_then(|value| value["id"].as_str()).unwrap_or(key);
            if found.iter().all(|space| space.id != *id) {
                let name = value.and_then(|value| value["name"].as_str()).unwrap_or("");
                found.push(Space {
                    id: id.to_owned(),
                    name: name.to_owned(),
                });
            }
        }
    };
    add(&response["space"]);
    for user in response
        .as_object()
        .into_iter()
        .flat_map(|users| users.values())
    {
        add(&user["space"]);
    }
    found
}

fn search_space(fetcher: &Fetcher<'_>, query: &str, space: &Space) -> Result<Vec<Value>, String> {
    let response = fetcher.post("search", &search_body(query, &space.id))?;
    let hits = response["results"]
        .as_array()
        .ok_or_else(|| missing("search", "results", &response))?;
    let mut records = Records::default();
    records.absorb(&response["recordMap"]);
    let mut found = Vec::new();
    for hit in hits {
        let Some(id) = hit["id"].as_str() else {
            continue;
        };
        let Some(block) = records.alive_block(id) else {
            continue;
        };
        let kind = block_type(block);
        let page = matches!(kind, "page" | "collection_view_page" | "collection_view");
        if !page && hit["isNavigable"].as_bool() != Some(true) {
            continue;
        }
        let title = display_title(block, &records);
        let mut item = json!({
            "id": id,
            "title": if title.trim().is_empty() { "Untitled" } else { title.trim() },
            "url": page_url(id),
            "type": kind,
            "space": space.name,
        });
        if let Some(edited) = block["last_edited_time"].as_i64() {
            item["last_edited_time"] = json!(iso(edited));
        }
        found.push(item);
    }
    Ok(found)
}
