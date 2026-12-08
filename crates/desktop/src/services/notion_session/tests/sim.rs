//! A small Notion: blocks that a write ([`WRITE`]) changes and `loadPageChunk` and
//! `syncRecordValuesMain` answer from, and canned answers for the rest. It keeps every request.
//! It knows the requests the web app sends and no others: a request of another name is answered with
//! HTTP 404, as Notion answered `submitTransaction` in a live run.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
};

use serde_json::{Map, Value, json};

use super::super::Transport;

/// The request that writes, as the web app's own scripts name it (read out of them, 2026-12-08). It is written out here, not
/// taken from the module under test, so that a module whose write goes elsewhere is told so by the simulation.
pub(crate) const WRITE: &str = "saveTransactionsFanout";

/// A UUID-shaped ID for fixtures.
pub(crate) fn uid(number: u32) -> String {
    format!("00000000-0000-4000-8000-{number:012}")
}

pub(crate) const SPACE: &str = "5a5a5a5a-0000-4000-8000-000000000001";

/// A block record's value, as the simulation keeps it.
pub(crate) fn block(
    id: &str,
    kind: &str,
    parent: &str,
    title: Value,
    children: &[String],
) -> Value {
    json!({
        "id": id, "type": kind, "parent_id": parent, "parent_table": "block", "alive": true,
        "space_id": SPACE, "properties": { "title": title }, "content": children,
    })
}

/// A workspace with a parent page that has two children of its own.
pub(crate) fn workspace() -> (Sim, String) {
    let sim = Sim::default();
    let parent = uid(1);
    let children = [uid(2), uid(3)];
    sim.add(
        &parent,
        block(&parent, "page", &uid(99), json!([["Parent"]]), &children),
    );
    sim.add(
        &children[0],
        block(&children[0], "text", &parent, json!([["old one"]]), &[]),
    );
    sim.add(
        &children[1],
        block(&children[1], "text", &parent, json!([["old two"]]), &[]),
    );
    (sim, parent)
}

#[derive(Default)]
pub(crate) struct Sim {
    pub blocks: RefCell<BTreeMap<String, Value>>,
    pub collections: RefCell<BTreeMap<String, Value>>,
    pub log: RefCell<Vec<(String, Value)>>,
    pub spaces: RefCell<Value>,
    pub searches: RefCell<BTreeMap<String, Result<Value, String>>>,
    pub query: RefCell<Option<Value>>,
    /// How many blocks beyond the page `loadPageChunk` carries; 0 means all.
    pub chunk_cap: Cell<usize>,
    /// Records come in the older envelope.
    pub old_envelope: Cell<bool>,
    /// The write answers 200 but does not keep tables or their rows.
    pub drop_tables: Cell<bool>,
    /// The write answers 200 but keeps the words of a block without its links.
    pub strip_links: Cell<bool>,
    pub fail_submit: RefCell<Option<String>>,
    /// `listBefore` puts the block at the end instead.
    pub ignore_before: Cell<bool>,
    /// The sort fields a `search` refuses with HTTP 400, as a live workspace refused `lastEdited` with no direction.
    pub refused_sorts: RefCell<Vec<String>>,
    /// The largest `limit` a `search` or a `queryCollection` takes; a larger one is refused with HTTP 400. 0 means any.
    pub max_limit: Cell<u64>,
    /// `queryCollection` answers with only the first `limit` of the row IDs the canned answer holds, and says how many there are.
    pub slice_rows: Cell<bool>,
}

impl Sim {
    /// Whether a request asks for more than `max_limit` allows.
    fn too_many(&self, limit: Option<u64>) -> bool {
        self.max_limit.get() > 0 && limit.is_some_and(|limit| limit > self.max_limit.get())
    }

    pub(crate) fn add(&self, id: &str, value: Value) {
        self.blocks.borrow_mut().insert(id.to_owned(), value);
    }

    /// The bodies of the requests made to `endpoint`, in order.
    pub(crate) fn requests(&self, endpoint: &str) -> Vec<Value> {
        self.log
            .borrow()
            .iter()
            .filter(|(name, _)| name == endpoint)
            .map(|(_, body)| body.clone())
            .collect()
    }

    pub(crate) fn block_of(&self, id: &str) -> Option<Value> {
        self.blocks.borrow().get(id).cloned()
    }

    fn record(&self, value: &Value) -> Value {
        if self.old_envelope.get() {
            json!({ "role": "editor", "value": value })
        } else {
            json!({ "value": { "value": value, "role": "editor" } })
        }
    }

    fn chunk(&self, page: &str) -> Value {
        let blocks = self.blocks.borrow();
        let (mut map, mut collections) = (Map::new(), Map::new());
        if let Some(found) = blocks.get(page) {
            map.insert(page.to_owned(), self.record(found));
            if found["parent_table"] == "collection" {
                let parent = found["parent_id"].as_str().unwrap_or("");
                if let Some(collection) = self.collections.borrow().get(parent) {
                    collections.insert(parent.to_owned(), self.record(collection));
                }
            }
            let (mut stack, mut taken) = (vec![page.to_owned()], 0);
            while let Some(next) = stack.pop() {
                let children: Vec<String> = blocks[&next]["content"]
                    .as_array()
                    .map(|ids| {
                        ids.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                for child in children {
                    let cap = self.chunk_cap.get();
                    if cap != 0 && taken >= cap {
                        break;
                    }
                    if map.contains_key(&child) {
                        continue;
                    }
                    if let Some(found) = blocks.get(&child) {
                        taken += 1;
                        map.insert(child.clone(), self.record(found));
                        stack.push(child);
                    }
                }
            }
        }
        json!({ "recordMap": { "block": map, "collection": collections } })
    }

    fn sync(&self, body: &Value) -> Value {
        let (mut blocks, mut collections) = (Map::new(), Map::new());
        for request in body["requests"].as_array().into_iter().flatten() {
            let id = request["id"].as_str().unwrap_or("");
            let (table, target) = match request["table"].as_str() {
                Some("collection") => (&self.collections, &mut collections),
                _ => (&self.blocks, &mut blocks),
            };
            let record = table
                .borrow()
                .get(id)
                .map_or_else(|| json!({}), |value| self.record(value));
            target.insert(id.to_owned(), record);
        }
        json!({ "recordMap": { "block": blocks, "collection": collections } })
    }

    fn submit(&self, body: &Value) -> Result<Value, String> {
        if let Some(error) = self.fail_submit.borrow().clone() {
            return Err(error);
        }
        let transaction = &body["transactions"][0];
        if transaction["spaceId"].as_str().is_none() || body["requestId"].as_str().is_none() {
            return Err("ValidationError: the transaction has no spaceId or requestId".into());
        }
        let mut blocks = self.blocks.borrow_mut();
        for op in transaction["operations"].as_array().into_iter().flatten() {
            let pointer = &op["pointer"];
            if pointer["table"] != "block" || pointer["spaceId"] != transaction["spaceId"] {
                return Err(
                    "ValidationError: an operation has no block pointer with the space".into(),
                );
            }
            let id = pointer["id"].as_str().unwrap_or("").to_owned();
            let path: Vec<&str> = op["path"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let args = &op["args"];
            match (op["command"].as_str().unwrap_or(""), path.as_slice()) {
                ("set", []) => {
                    let dropped = matches!(args["type"].as_str(), Some("table" | "table_row"));
                    if !(self.drop_tables.get() && dropped) {
                        let mut kept = args.clone();
                        if self.strip_links.get() {
                            strip_links(&mut kept);
                        }
                        blocks.insert(id, kept);
                    }
                }
                ("update", []) => {
                    if let Some(Value::Object(block)) = blocks.get_mut(&id) {
                        block.extend(args.as_object().cloned().unwrap_or_default());
                    }
                }
                (command @ ("listAfter" | "listBefore"), ["content"]) => {
                    let Some(Value::Object(parent)) = blocks.get_mut(&id) else {
                        if self.drop_tables.get() {
                            // The part of the write that never landed.
                            continue;
                        }
                        return Err(format!("ValidationError: no block {id} to list under"));
                    };
                    let list = parent.entry("content").or_insert_with(|| json!([]));
                    let ids = list
                        .as_array_mut()
                        .ok_or("ValidationError: content is not a list")?;
                    let anchor_key = if command == "listAfter" {
                        "after"
                    } else {
                        "before"
                    };
                    let anchor = args[anchor_key]
                        .as_str()
                        .and_then(|anchor| ids.iter().position(|item| item == anchor));
                    let at = match (command, anchor) {
                        ("listBefore", _) if self.ignore_before.get() => ids.len(),
                        ("listAfter", Some(found)) => found + 1,
                        ("listAfter", None) => ids.len(),
                        (_, Some(found)) => found,
                        (_, None) => 0,
                    };
                    ids.insert(at, args["id"].clone());
                }
                ("listRemove", ["content"]) => {
                    let Some(Value::Object(parent)) = blocks.get_mut(&id) else {
                        return Err(format!("ValidationError: no block {id} to list under"));
                    };
                    if let Some(ids) = parent.get_mut("content").and_then(Value::as_array_mut) {
                        ids.retain(|item| item != &args["id"]);
                    }
                }
                (command, path) => {
                    return Err(format!(
                        "ValidationError: unknown operation {command} at {path:?}"
                    ));
                }
            }
        }
        Ok(json!({}))
    }
}

impl Transport for Sim {
    fn post(&self, endpoint: &str, body: &Value) -> Result<Value, String> {
        self.log
            .borrow_mut()
            .push((endpoint.to_owned(), body.clone()));
        match endpoint {
            "loadPageChunk" => Ok(self.chunk(body["pageId"].as_str().unwrap_or(""))),
            "syncRecordValuesMain" => Ok(self.sync(body)),
            WRITE => self.submit(body),
            "getSpaces" => Ok(self.spaces.borrow().clone()),
            "search" if self.refused_sorts.borrow().iter().any(|field| body["sort"]["field"] == field.as_str()) => {
                Err("Notion answered HTTP 400 for search: ValidationError: Something went wrong. (400)".into())
            }
            "search" if self.too_many(body["limit"].as_u64()) => {
                Err("Notion answered HTTP 400 for search: ValidationError: limit is too large (400)".into())
            }
            "search" => self
                .searches
                .borrow()
                .get(body["spaceId"].as_str().unwrap_or(""))
                .cloned()
                .unwrap_or_else(|| Err("search: no such space".into())),
            "queryCollection" => {
                let limit = body["loader"]["reducers"]["collection_group_results"]["limit"].as_u64();
                if self.too_many(limit) {
                    return Err("Notion answered HTTP 400 for queryCollection: ValidationError: limit is too large (400)".into());
                }
                let mut answer = self
                    .query
                    .borrow()
                    .clone()
                    .ok_or_else(|| "queryCollection: nothing canned".to_owned())?;
                if self.slice_rows.get() {
                    let reducer = &mut answer["result"]["reducerResults"]["collection_group_results"];
                    if let Some(ids) = reducer["blockIds"].as_array().cloned() {
                        reducer["total"] = json!(ids.len());
                        let kept: Vec<Value> = ids.into_iter().take(limit.unwrap_or(0) as usize).collect();
                        reducer["blockIds"] = json!(kept);
                    }
                }
                Ok(answer)
            }
            other => Err(format!("Notion answered HTTP 404 for {other} (empty answer)")),
        }
    }
}

/// Takes the link marks out of the rich text of a block's properties.
fn strip_links(block: &mut Value) {
    let Some(Value::Object(properties)) = block.get_mut("properties") else {
        return;
    };
    for rich in properties.values_mut().filter_map(Value::as_array_mut) {
        for segment in rich.iter_mut().filter_map(Value::as_array_mut) {
            if let Some(Value::Array(marks)) = segment.get_mut(1) {
                marks.retain(|mark| mark[0] != "a");
            }
        }
    }
}
