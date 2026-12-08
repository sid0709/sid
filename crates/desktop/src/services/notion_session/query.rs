//! `notion_query`: the rows of a database.

use serde_json::{Map, Value, json};

use super::{
    api::{Fetcher, missing, not_visible, query_collection_body},
    args::{notion_id, optional_text, page_url},
    filter::{Filter, parse_filter},
    records::{Records, block_type},
    richtext::{Stats, title_of, to_markdown},
};

/// How many rows are asked for, the fewest first. 100 is what a live run read a task list with (VERIFIED); a larger number is asked only
/// when the database has more rows than the last answer held, and when Notion refuses it the rows already read stand, said to be
/// only the first of them. The list is not cut for the model: a run that was given 25 rows of a list of 33 (and 17 of them, for the
/// length of the answer) looked for the row it needed among them.
const LIMITS: [u64; 3] = [100, 1_000, 10_000];

pub(super) fn run(fetcher: &Fetcher<'_>, args: &Value) -> Result<Value, String> {
    let id = notion_id(args, "data_source_id")?;
    // Rows are not paged: a cursor has nothing to continue, and is taken so it does not stop a caller.
    optional_text(args, "cursor", 500)?;
    let filter = parse_filter(args.get("filter"))?;
    let mut records = Records::default();
    fetcher.sync_into(&mut records, &[("block", &id)])?;
    if records.alive_block(&id).is_none() {
        // Not a block: it may be the ID of a collection. A database's own ID takes the first
        // request only, the one shape of this kind that has been seen to work.
        fetcher.sync_into(&mut records, &[("collection", &id)])?;
    }
    let (collection, view) = resolve(fetcher, &mut records, &id)?;
    let Read {
        response,
        ids,
        total,
        more,
    } = read_rows(fetcher, &collection, &view)?;
    records.absorb(&response["recordMap"]);
    let schema = records
        .collection(&collection)
        .map(|collection| collection["schema"].clone());
    // A filter on a property the database does not have would pass no row, and say nothing: the
    // run would read the whole list to find out what the properties are called.
    if let Some(name) = filter.as_ref().and_then(Filter::property)
        && let Some(names) = schema.as_ref().map(property_names)
        && !names.is_empty()
        && !names.iter().any(|known| known.eq_ignore_ascii_case(name))
    {
        return Err(format!(
            "The database has no property \"{name}\". Its properties are: {}. Name one of them in the filter.",
            names.join(", ")
        ));
    }
    let mut rows = Vec::new();
    for row_id in &ids {
        let Some(block) = records.alive_block(row_id) else {
            continue;
        };
        let fields = fields_of(block, schema.as_ref(), &records);
        if filter
            .as_ref()
            .is_some_and(|filter| !filter.passes(&fields))
        {
            continue;
        }
        rows.push(json!({
            "id": row_id,
            "title": title_of(block, &records),
            "properties": fields,
            "url": page_url(row_id),
        }));
    }
    // What says the list is partial comes before the rows: a result is cut at its end when it is long, and the rows are most of it. A
    // run was shown 17 of 25 rows, never saw the note that closed the list, and looked for the row it needed among the 17.
    let mut out = Map::new();
    if let Some(total) = total {
        out.insert("total".into(), json!(total));
    }
    if more {
        let applied = if filter.is_some() {
            " The filter was applied to those rows only."
        } else {
            ""
        };
        out.insert(
            "note".into(),
            json!(format!(
                "Only the first {} rows were read.{applied}",
                ids.len()
            )),
        );
    }
    out.insert("rows".into(), json!(rows));
    out.insert("next_cursor".into(), Value::Null);
    Ok(Value::Object(out))
}

/// What one answer to `queryCollection` held: the rows' IDs, how many the database has when it says, and whether it has more than were read.
struct Read {
    response: Value,
    ids: Vec<String>,
    total: Option<u64>,
    more: bool,
}

/// The rows, asked for in larger and larger numbers until they are all read (`LIMITS`). The first answer must come; a larger one that is
/// refused, or that makes no sense, leaves the rows already read.
fn read_rows(fetcher: &Fetcher<'_>, collection: &str, view: &str) -> Result<Read, String> {
    let mut best: Option<Read> = None;
    for limit in LIMITS {
        let asked = fetcher
            .post(
                "queryCollection",
                &query_collection_body(collection, view, limit),
            )
            .and_then(rows_of);
        match asked {
            Ok(read) => {
                let done = !read.more;
                best = Some(read);
                if done {
                    break;
                }
            }
            Err(error) if best.is_none() => return Err(error),
            Err(_) => break,
        }
    }
    best.ok_or_else(|| "queryCollection was not asked".to_owned())
}

fn rows_of(response: Value) -> Result<Read, String> {
    let result = &response["result"];
    let reducer = &result["reducerResults"]["collection_group_results"];
    let ids: Vec<String> = reducer["blockIds"]
        .as_array()
        .or_else(|| result["blockIds"].as_array())
        .ok_or_else(|| {
            missing(
                "queryCollection",
                "result.reducerResults.collection_group_results.blockIds",
                &response,
            )
        })?
        .iter()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect();
    let total = reducer["total"]
        .as_u64()
        .or_else(|| result["total"].as_u64());
    let more = reducer["hasMore"].as_bool() == Some(true)
        || [total, result["sizeHint"].as_u64()]
            .into_iter()
            .flatten()
            .any(|count| count > ids.len() as u64);
    Ok(Read {
        response,
        ids,
        total,
        more,
    })
}

/// The collection and the view to read it through, from a database block's ID, or from a
/// collection's ID (whose parent is the database block).
fn resolve(
    fetcher: &Fetcher<'_>,
    records: &mut Records,
    id: &str,
) -> Result<(String, String), String> {
    let mut collection = id.to_owned();
    let mut database = id.to_owned();
    if records.alive_block(id).is_none() {
        let parent = records
            .collection(id)
            .and_then(|found| found["parent_id"].as_str())
            .ok_or_else(|| not_visible("database", id))?
            .to_owned();
        fetcher.sync_into(records, &[("block", &parent)])?;
        database = parent;
    }
    let block = records
        .alive_block(&database)
        .ok_or_else(|| not_visible("database", &database))?;
    let kind = block_type(block);
    if !matches!(kind, "collection_view" | "collection_view_page") {
        return Err(format!(
            "{id} is a {kind} block, not a database. Give the ID of the database page."
        ));
    }
    if let Some(found) = block["collection_id"]
        .as_str()
        .or_else(|| block["format"]["collection_pointer"]["id"].as_str())
    {
        collection = found.to_owned();
    }
    let view = block["view_ids"][0]
        .as_str()
        .ok_or("The database has no view to read its rows through.")?;
    Ok((collection, view.to_owned()))
}

/// The names a collection gives its properties.
fn property_names(schema: &Value) -> Vec<String> {
    schema
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(_, property)| property["name"].as_str())
        .map(str::to_owned)
        .collect()
}

/// A row's fields by the names its collection gives them, as Markdown text; empty ones left out.
fn fields_of(block: &Value, schema: Option<&Value>, records: &Records) -> Map<String, Value> {
    let mut fields = Map::new();
    for (key, rich) in block["properties"].as_object().into_iter().flatten() {
        let name = schema
            .and_then(|schema| schema[key.as_str()]["name"].as_str())
            .unwrap_or(key);
        let text = to_markdown(rich, records, &mut Stats::default());
        if !text.trim().is_empty() {
            fields.insert(name.to_owned(), Value::String(text));
        }
    }
    fields
}
