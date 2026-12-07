//! `notion_page`: a page read as Markdown, or as its properties.

use serde_json::{Map, Value, json};

use super::{
    api::{Fetcher, not_visible},
    args::{notion_id, page_url},
    records::{Records, alive, block_type},
    render::render_page,
    richtext::{Stats, title_of, to_markdown},
    time::iso,
};

pub(super) fn run(fetcher: &Fetcher<'_>, args: &Value) -> Result<Value, String> {
    let id = notion_id(args, "page_id")?;
    let view = args["view"]
        .as_str()
        .filter(|view| matches!(*view, "markdown" | "properties"))
        .ok_or("Choose properties or markdown for the page view.")?;
    let mut records = fetcher.load_page(&id)?;
    let block = records
        .block(&id)
        .cloned()
        .ok_or_else(|| not_visible("page", &id))?;
    if !alive(&block) {
        return Err(format!("The page {id} is in the trash."));
    }
    if view == "markdown" {
        let mut stats = Stats::default();
        let rendered = render_page(&records, &id, &mut stats);
        let mut out = json!({
            "page_id": id,
            "title": title_of(&block, &records),
            "url": page_url(&id),
            "markdown": rendered.markdown,
            "blocks": stats.blocks,
            "truncated": rendered.truncated,
        });
        if matches!(
            block_type(&block),
            "collection_view_page" | "collection_view"
        ) {
            out["note"] = json!("This is a database. Read its rows with notion_query and this ID.");
        }
        return Ok(out);
    }
    properties(fetcher, &mut records, &id, &block)
}

fn properties(
    fetcher: &Fetcher<'_>,
    records: &mut Records,
    id: &str,
    block: &Value,
) -> Result<Value, String> {
    let parent = block["parent_id"].as_str().unwrap_or("");
    let parent_table = block["parent_table"].as_str().unwrap_or("");
    if parent_table == "collection" && records.collection(parent).is_none() {
        // The names of the fields are a nicety: a page whose collection cannot be read still
        // has its fields, under their own keys.
        let _ = fetcher.sync_into(records, &[("collection", parent)]);
    }
    let schema = records
        .collection(parent)
        .map(|collection| &collection["schema"]);
    let mut fields = Map::new();
    if let Some(properties) = block["properties"].as_object() {
        for (key, rich) in properties {
            let name = schema
                .and_then(|schema| schema[key.as_str()]["name"].as_str())
                .unwrap_or(key);
            let text = to_markdown(rich, records, &mut Stats::default());
            if !text.trim().is_empty() {
                fields.insert(name.to_owned(), Value::String(text));
            }
        }
    }
    let time = |key: &str| block[key].as_i64().map(iso);
    Ok(json!({
        "page_id": id,
        "title": title_of(block, records),
        "url": page_url(id),
        "type": block_type(block),
        "parent_id": parent,
        "parent_table": parent_table,
        "created_time": time("created_time"),
        "last_edited_time": time("last_edited_time"),
        "properties": fields,
    }))
}
