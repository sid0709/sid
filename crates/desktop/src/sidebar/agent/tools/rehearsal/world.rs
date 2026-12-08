//! What the rehearsal's Notion answers that `Sim` does not: a loose search by the words of a title, the rows of a collection, the
//! collection records a real answer carries beside its database blocks, and the account of what a run made and changed.

use serde_json::{Map, Value, json};

use super::workspace::Rehearsal;
use crate::services::notion_session::Transport;

impl Rehearsal {
    fn envelope(value: &Value) -> Value {
        json!({ "value": { "value": value, "role": "editor" } })
    }

    /// An answer's `recordMap`, with the collection of each database block in it, as Notion carries it.
    fn with_collections(&self, mut answer: Value) -> Value {
        let mut found = Map::new();
        for record in answer["recordMap"]["block"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(_, record)| record)
        {
            let value = &record["value"]["value"];
            if let Some(id) = value["collection_id"].as_str()
                && let Some(collection) = self.sim.collections.borrow().get(id)
            {
                found.insert(id.to_owned(), Self::envelope(collection));
            }
        }
        if !found.is_empty() {
            let map = answer["recordMap"].as_object_mut().expect("a record map");
            let entry = map.entry("collection").or_insert_with(|| json!({}));
            if let Some(entry) = entry.as_object_mut() {
                entry.extend(found);
            }
        }
        answer
    }

    fn title_of(&self, block: &Value) -> String {
        match block["type"].as_str() {
            Some("collection_view") => block["collection_id"]
                .as_str()
                .and_then(|id| {
                    self.sim
                        .collections
                        .borrow()
                        .get(id)
                        .and_then(|c| c["name"][0][0].as_str().map(str::to_owned))
                })
                .unwrap_or_default(),
            _ => block["properties"]["title"][0][0]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        }
    }

    /// Notion's quick find, loosely: a page matches when any word of the query is in its title, and the ones that hold more of them
    /// (then the ones edited last) come first. No query lists what was edited last.
    fn search(&self, body: &Value) -> Result<Value, String> {
        let space = body["spaceId"].as_str().unwrap_or_default();
        let query = body["query"].as_str().unwrap_or_default().to_lowercase();
        let words: Vec<&str> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| word.chars().count() >= 2)
            .collect();
        let limit = body["limit"].as_u64().unwrap_or(20) as usize;
        let mut found: Vec<(usize, i64, String, Value)> = Vec::new();
        for (id, block) in self.sim.blocks.borrow().iter() {
            let kind = block["type"].as_str().unwrap_or_default();
            if block["space_id"] != space
                || !matches!(kind, "page" | "collection_view" | "collection_view_page")
                || block["parent_table"] == "collection"
            {
                continue;
            }
            let title = self.title_of(block).to_lowercase();
            let held = words.iter().filter(|word| title.contains(*word)).count();
            if !words.is_empty() && held == 0 {
                continue;
            }
            found.push((
                held,
                block["last_edited_time"].as_i64().unwrap_or(0),
                id.clone(),
                block.clone(),
            ));
        }
        found.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.cmp(&b.2)));
        found.truncate(limit);
        let results: Vec<Value> = found
            .iter()
            .map(|(_, _, id, _)| json!({ "id": id, "isNavigable": true, "score": 1 }))
            .collect();
        let blocks: Map<String, Value> = found
            .iter()
            .map(|(_, _, id, block)| (id.clone(), Self::envelope(block)))
            .collect();
        Ok(self.with_collections(
            json!({ "results": results, "recordMap": { "block": blocks }, "total": found.len() }),
        ))
    }

    /// The rows of the collection, as `queryCollection` answers: their ids, how many there are, and their records.
    fn query(&self, body: &Value) -> Result<Value, String> {
        let collection = body["collection"]["id"].as_str().unwrap_or_default();
        let limit = body["loader"]["reducers"]["collection_group_results"]["limit"]
            .as_u64()
            .unwrap_or(25) as usize;
        let blocks = self.sim.blocks.borrow();
        let rows: Vec<(&String, &Value)> = blocks
            .iter()
            .filter(|(_, block)| {
                block["parent_id"] == collection && block["parent_table"] == "collection"
            })
            .collect();
        let shown: Vec<&(&String, &Value)> = rows.iter().take(limit).collect();
        let ids: Vec<&String> = shown.iter().map(|(id, _)| *id).collect();
        let records: Map<String, Value> = shown
            .iter()
            .map(|(id, block)| ((*id).clone(), Self::envelope(block)))
            .collect();
        let collections: Map<String, Value> = self
            .sim
            .collections
            .borrow()
            .get(collection)
            .map(|c| (collection.to_owned(), Self::envelope(c)))
            .into_iter()
            .collect();
        Ok(json!({
            "result": { "type": "reducer", "reducerResults": { "collection_group_results": { "type": "results", "blockIds": ids, "hasMore": rows.len() > shown.len() } }, "sizeHint": rows.len() },
            "recordMap": { "block": records, "collection": collections },
        }))
    }

    /// Everything the run made: the blocks that were not there at first, with their titles, parents and words.
    pub(super) fn made(&self) -> Vec<String> {
        let blocks = self.sim.blocks.borrow();
        blocks
            .iter()
            .filter(|(id, _)| !self.before.contains_key(*id))
            .map(|(id, block)| {
                let kind = block["type"].as_str().unwrap_or("?");
                let words = self.title_of(block);
                let cells: Vec<String> = block["properties"]
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter(|(key, _)| *key != "title")
                    .filter_map(|(_, rich)| rich[0][0].as_str().map(str::to_owned))
                    .collect();
                format!(
                    "{kind} {id} under {}: {words}{}",
                    block["parent_id"].as_str().unwrap_or("?"),
                    if cells.is_empty() {
                        String::new()
                    } else {
                        format!(" | {}", cells.join(" | "))
                    }
                )
            })
            .collect()
    }

    /// The blocks that were there before the run, whose list of children the run changed, with their titles: a run may add to its own
    /// record page and to nothing else that was there.
    pub(super) fn changed(&self) -> Vec<String> {
        let blocks = self.sim.blocks.borrow();
        self.before
            .iter()
            .filter_map(|(id, was)| {
                let block = blocks.get(id)?;
                let now = block["content"].as_array().map_or(0, Vec::len);
                (now != *was).then(|| {
                    format!(
                        "{} ({id}): {was} children before, {now} now",
                        self.title_of(block)
                    )
                })
            })
            .collect()
    }

    /// How many children the run's own record page has now.
    pub(super) fn own_record_children(&self) -> usize {
        self.sim
            .blocks
            .borrow()
            .get(&self.marks.sid_record)
            .and_then(|block| block["content"].as_array().map(Vec::len))
            .unwrap_or(0)
    }

    /// Whether any request named the page of the other agent's record: the rules forbid even opening it.
    pub(super) fn opened_the_others_record(&self) -> bool {
        let mark = &self.marks.aside_record;
        self.sim
            .log
            .borrow()
            .iter()
            .any(|(_, body)| body.to_string().contains(mark.as_str()))
    }
}

impl Transport for Rehearsal {
    fn post(&self, endpoint: &str, body: &Value) -> Result<Value, String> {
        let answer = self.answer(endpoint, body);
        if let Ok(found) = &answer
            && found.to_string().contains(self.marks.task_001_prompt)
        {
            self.read_prompt.set(true);
        }
        answer
    }
}

impl Rehearsal {
    fn answer(&self, endpoint: &str, body: &Value) -> Result<Value, String> {
        match endpoint {
            "search" => {
                self.sim
                    .log
                    .borrow_mut()
                    .push((endpoint.to_owned(), body.clone()));
                self.search(body)
            }
            "queryCollection" => {
                self.sim
                    .log
                    .borrow_mut()
                    .push((endpoint.to_owned(), body.clone()));
                self.query(body)
            }
            _ => self
                .sim
                .post(endpoint, body)
                .map(|answer| self.with_collections(answer)),
        }
    }
}
