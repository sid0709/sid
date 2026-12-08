//! Tests of the Notion session module, against a small simulation of the parts of Notion it
//! talks to (`sim.rs`): what a call asks of Notion, what it makes of the answers, and what it
//! writes.

mod args;
mod create;
mod insert;
mod markdown;
mod query;
mod read;
mod render;
mod replace;
mod robust;
mod search;
mod spaces;
pub(crate) mod sim;

use serde_json::Value;

use self::sim::Sim;
use super::{Transport, WRITE_ENDPOINT, call};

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
            "notion_replace",
            "notion_search"
        ]
    );
    for name in &names {
        let schema = catalog[*name].input_schema.as_ref().expect("a schema");
        assert_eq!(schema["additionalProperties"], false, "{name}");
        assert_eq!(
            super::is_read(name),
            !matches!(
                *name,
                "notion_create_page" | "notion_insert" | "notion_replace"
            )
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

#[test]
fn a_write_goes_to_the_request_the_web_app_sends_and_to_no_other() {
    // `saveTransactionsFanout` is how the web app's own scripts name the request that writes. The
    // name this module first used, `submitTransaction`, is none of the web app's: a live run was
    // answered HTTP 404 for it and wrote nothing, which every write test then missed because the
    // simulation answered to that name too.
    assert_eq!(WRITE_ENDPOINT, sim::WRITE);
    let old = Sim::default()
        .post("submitTransaction", &serde_json::json!({}))
        .unwrap_err();
    assert!(old.contains("HTTP 404"), "{old}");

    let (sim, parent) = sim::workspace();
    let out = run(
        &sim,
        "notion_create_page",
        serde_json::json!({ "parent_page_id": parent, "title": "T", "markdown": "text" }),
    )
    .unwrap();
    assert_eq!(out["verified"], true);
    let mut sent: Vec<String> = sim
        .log
        .borrow()
        .iter()
        .map(|(name, _)| name.clone())
        .collect();
    sent.sort();
    sent.dedup();
    assert_eq!(sent, ["loadPageChunk", sim::WRITE, "syncRecordValuesMain"]);
}
