//! `notion_search`: pages of the signed-in user's spaces, found by title and content.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::{
    api::{Fetcher, get_spaces_body, missing, search_body, sort_last_edited, sort_relevance},
    args::{optional_text, page_url},
    records::{Records, block_type, unwrap_record},
    richtext::display_title,
    time::iso,
};

/// The most spaces one search asks. The results are shared out among the spaces asked, so that a large space cannot take the
/// head of the list: a run of 2026-12-07 never reached the space its target was in, because the first one filled the list. The
/// list is not cut: each space gives all it was asked for.
const MAX_SPACES: usize = 6;
/// How many results a space is asked for, the most first: 20 is what the web app's quick find asks (VERIFIED against a live
/// workspace); a larger number is not, and when Notion refuses it the search is asked again for the next.
const SEARCH_LIMITS: [u64; 2] = [100, 20];

struct Space {
    id: String,
    name: String,
}

pub(super) fn run(fetcher: &Fetcher<'_>, args: &Value) -> Result<Value, String> {
    let query = optional_text(args, "query", 500)?.unwrap_or("").trim();
    // A search is not paged, so a cursor has nothing to continue. It is taken, not refused, so
    // that a caller that passes one back is not stopped.
    optional_text(args, "cursor", 500)?;
    let wanted = optional_text(args, "space", 200)?
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let response = fetcher.post("getSpaces", &get_spaces_body())?;
    let spaces = spaces_of(&response);
    if spaces.is_empty() {
        return Err(missing("getSpaces", "any space", &response));
    }
    // One space when the request names it (the work is to be done in that space), else each of them.
    let asked: Vec<&Space> = match wanted {
        Some(name) => vec![chosen(&spaces, name)?],
        None => spaces.iter().take(MAX_SPACES).collect(),
    };
    let mut found: Vec<Vec<Value>> = Vec::new();
    let mut warnings = Vec::new();
    let mut last_error = String::new();
    for space in &asked {
        match search_space(fetcher, query, space) {
            Ok(items) => found.push(items),
            Err(error) => {
                warnings.push(format!("{}: {error}", space.name));
                last_error = error;
            }
        }
    }
    if warnings.len() == asked.len() {
        return Err(last_error);
    }
    let results = shared(found);
    let listed: Vec<Value> = spaces
        .iter()
        .map(|space| json!({ "id": space.id, "name": space.name }))
        .collect();
    // What says the answer is partial (a space that could not be searched) comes before the results, as it does in a query's: a result
    // is cut at its end when it is long.
    let mut out = serde_json::Map::new();
    if !warnings.is_empty() {
        out.insert("warnings".into(), json!(warnings));
    }
    out.insert("results".into(), json!(results));
    out.insert("spaces".into(), json!(listed));
    out.insert("next_cursor".into(), Value::Null);
    Ok(Value::Object(out))
}

/// The results of each space, one from each in turn, so that every space asked has its share of the list; a page found in two
/// spaces is listed once.
fn shared(found: Vec<Vec<Value>>) -> Vec<Value> {
    let mut results = Vec::new();
    let mut seen = BTreeSet::new();
    let longest = found.iter().map(Vec::len).max().unwrap_or(0);
    for at in 0..longest {
        for items in &found {
            if let Some(item) = items.get(at)
                && seen.insert(item["id"].as_str().unwrap_or_default().to_owned())
            {
                results.push(item.clone());
            }
        }
    }
    results
}

/// A name as it is compared: the quotes and apostrophes of any style alike, the case and the spacing ignored.
fn plain(name: &str) -> String {
    let straight: String = name
        .chars()
        .map(|c| {
            if matches!(c, '\u{2019}' | '\u{2018}' | '\u{02bc}' | '\u{00b4}' | '`') {
                '\''
            } else {
                c
            }
        })
        .collect();
    straight
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The space a request names: by its ID, by its name as written, or by a name it holds or is held by when that is one space only.
fn chosen<'a>(spaces: &'a [Space], asked: &str) -> Result<&'a Space, String> {
    let want = plain(asked);
    if let Some(space) = spaces
        .iter()
        .find(|space| space.id == asked || plain(&space.name) == want)
    {
        return Ok(space);
    }
    let near: Vec<&Space> = spaces
        .iter()
        .filter(|space| {
            let name = plain(&space.name);
            !name.is_empty() && !want.is_empty() && (name.contains(&want) || want.contains(&name))
        })
        .collect();
    let names = |list: &[&Space]| {
        list.iter()
            .map(|space| format!("\"{}\"", space.name))
            .collect::<Vec<_>>()
            .join(", ")
    };
    match near.as_slice() {
        [one] => Ok(one),
        [] => Err(format!(
            "No Notion space of this account is named \"{asked}\". Its spaces are: {}.",
            names(&spaces.iter().collect::<Vec<_>>())
        )),
        several => Err(format!(
            "\"{asked}\" fits more than one space: {}. Give the whole name.",
            names(several)
        )),
    }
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
    // A word is searched by relevance, as the web app does. An empty query asks for what was edited last, which Notion may
    // refuse in the form tried first (a live run had it refused); the same query by relevance is tried before giving up.
    let sorts = if query.is_empty() {
        vec![sort_last_edited(), sort_relevance()]
    } else {
        vec![sort_relevance()]
    };
    let mut refused = String::new();
    let mut answered = None;
    'asked: for limit in SEARCH_LIMITS {
        for sort in &sorts {
            match fetcher.post("search", &search_body(query, &space.id, sort, limit)) {
                Ok(response) => {
                    answered = Some(response);
                    break 'asked;
                }
                Err(error) => refused = error,
            }
        }
    }
    let Some(response) = answered else {
        // Only a refusal (an HTTP 4xx) is a refusal of the empty search; a busy Notion is not.
        let hint = if query.is_empty() && refused.contains("HTTP 4") {
            " An empty search may be refused: search a word of the page's title instead."
        } else {
            ""
        };
        return Err(format!("{refused}{hint}"));
    };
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
