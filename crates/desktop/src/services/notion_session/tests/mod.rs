//! Tests of the Notion session module, against a small simulation of the parts of Notion it
//! talks to (`sim.rs`): what a call asks of Notion, what it makes of the answers, and what it
//! writes.

mod args;
mod create;
mod insert;
mod markdown;
mod read;
mod render;
mod robust;
mod search;
pub(crate) mod sim;

use serde_json::Value;

use self::sim::Sim;
use super::{Transport, call};

/// A tool call against the simulation.
fn run(sim: &Sim, tool: &str, args: Value) -> Result<Value, String> {
    call(sim, tool, &args)
}

/// A transport that answers every request with the same thing.
struct Canned(Result<Value, String>);

impl Transport for Canned {
    fn post(&self, _: &str, _: &Value) -> Result<Value, String> {
        self.0.clone()
    }
}

#[test]
fn the_catalog_has_the_tools_of_the_official_connection_and_reads_are_marked() {
    let catalog = super::catalog();
    let names: Vec<&str> = catalog.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "notion_create_page",
            "notion_insert",
            "notion_page",
            "notion_query",
            "notion_search"
        ]
    );
    for name in &names {
        let schema = catalog[*name].input_schema.as_ref().expect("a schema");
        assert_eq!(schema["additionalProperties"], false, "{name}");
        assert_eq!(
            super::is_read(name),
            !matches!(*name, "notion_create_page" | "notion_insert")
        );
    }
    assert!(!super::is_read("notion_delete"));
    assert_eq!(
        run(&Sim::default(), "notion_delete", serde_json::json!({})).unwrap_err(),
        "This Notion tool is unavailable."
    );
    assert!(
        call(
            &Sim::default(),
            "notion_page",
            &serde_json::json!("not an object")
        )
        .is_err()
    );
}
