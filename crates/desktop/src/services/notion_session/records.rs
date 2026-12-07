//! The records a response carries, taken out of whichever envelope Notion put them in.

use std::collections::BTreeMap;

use serde_json::Value;

#[derive(Default)]
pub(super) struct Records {
    blocks: BTreeMap<String, Value>,
    collections: BTreeMap<String, Value>,
    users: BTreeMap<String, Value>,
}

impl Records {
    /// Keeps what a `recordMap` holds. A record with no value (no access, or gone) is not kept.
    pub(super) fn absorb(&mut self, record_map: &Value) {
        keep(record_map, "block", &mut self.blocks);
        keep(record_map, "collection", &mut self.collections);
        keep(record_map, "notion_user", &mut self.users);
    }

    pub(super) fn block(&self, id: &str) -> Option<&Value> {
        self.blocks.get(id)
    }

    /// A block that is not in the trash.
    pub(super) fn alive_block(&self, id: &str) -> Option<&Value> {
        self.blocks.get(id).filter(|block| alive(block))
    }

    pub(super) fn collection(&self, id: &str) -> Option<&Value> {
        self.collections.get(id)
    }

    pub(super) fn user(&self, id: &str) -> Option<&Value> {
        self.users.get(id)
    }

    pub(super) fn len(&self) -> usize {
        self.blocks.len()
    }
}

fn keep(record_map: &Value, table: &str, into: &mut BTreeMap<String, Value>) {
    let Some(records) = record_map.get(table).and_then(Value::as_object) else {
        return;
    };
    for (id, record) in records {
        if let Some(value) = unwrap_record(record)
            .filter(|value| value.as_object().is_some_and(|map| !map.is_empty()))
        {
            into.insert(id.clone(), value.clone());
        }
    }
}

/// The value of a record: `{value: {..}}` in the older envelope, `{value: {value: {..}, role}}`
/// in the newer one. A block carries its own `id`, so an inner `value` object beside no `id` is
/// the envelope.
pub(super) fn unwrap_record(record: &Value) -> Option<&Value> {
    let inner = record.get("value").filter(|inner| inner.is_object())?;
    match inner.get("value") {
        Some(deeper) if deeper.is_object() && inner.get("id").is_none() => Some(deeper),
        _ => Some(inner),
    }
}

pub(super) fn alive(block: &Value) -> bool {
    block.get("alive").and_then(Value::as_bool).unwrap_or(true)
}

pub(super) fn block_type(block: &Value) -> &str {
    block.get("type").and_then(Value::as_str).unwrap_or("")
}

/// The ids of a block's children, in order.
pub(super) fn content(block: &Value) -> Vec<&str> {
    block
        .get("content")
        .and_then(Value::as_array)
        .map(|ids| ids.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default()
}

/// The names of an object's keys, for a message that must say what a response held without
/// saying any of it.
pub(super) fn key_names(value: &Value) -> String {
    match value {
        Value::Object(map) if map.is_empty() => "none".into(),
        Value::Object(map) => {
            let shown: Vec<&str> = map.keys().map(String::as_str).take(12).collect();
            let more = if map.len() > shown.len() { ", …" } else { "" };
            format!("{}{more}", shown.join(", "))
        }
        Value::Array(_) => "none, the body is a list".into(),
        Value::String(_) => "none, the body is text".into(),
        Value::Null => "none, the body is empty".into(),
        _ => "none, the body is a single value".into(),
    }
}
