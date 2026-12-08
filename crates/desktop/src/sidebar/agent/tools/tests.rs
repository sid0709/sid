use std::{
    sync::{Arc, mpsc},
    thread,
};

use serde_json::json;
use sid_harness::{ports::ToolPort, resource::ResourceKind, tools::Tool};

use super::{Tools, present};
use crate::sidebar::agent::{Event, session::Channel};

fn session_tools() -> (Tools, Vec<Tool>, mpsc::Receiver<Event>) {
    let (events, calls) = mpsc::channel();
    let channel = Arc::new(Channel::new(
        events,
        Arc::default(),
        "https://app.notion.com",
    ));
    let (mut tools, mut catalog) = Tools::catalog(None).unwrap();
    assert!(
        catalog.is_empty(),
        "with no connected profile there are no tools of its own"
    );
    catalog.extend(tools.with_notion_session(channel));
    (tools, catalog, calls)
}

fn tool<'a>(catalog: &'a [Tool], id: &str) -> &'a Tool {
    catalog
        .iter()
        .find(|tool| tool.id == id)
        .unwrap_or_else(|| panic!("{id} is in the catalog"))
}

#[test]
fn the_signed_in_notion_session_adds_six_tools_that_need_no_token_or_store() {
    let (_, catalog, _) = session_tools();
    let ids: Vec<&str> = catalog.iter().map(|tool| tool.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "notion-session-create_page",
            "notion-session-insert",
            "notion-session-page",
            "notion-session-query",
            "notion-session-replace",
            "notion-session-search"
        ]
    );
    for tool in &catalog {
        assert_eq!(tool.kind, ResourceKind::App);
        assert!(tool.title.starts_with("Notion"), "{}", tool.title);
        // The model is told what the tool takes, as it is for the tools of a server.
        assert!(tool.description.contains("Input schema:"), "{}", tool.id);
    }
}

#[test]
fn reads_of_the_persons_own_pages_run_without_a_question_and_writes_ask() {
    let (tools, catalog, _) = session_tools();
    for read in [
        "notion-session-page",
        "notion-session-query",
        "notion-session-search",
    ] {
        assert!(tools.approved_read(tool(&catalog, read)), "{read}");
    }
    for write in [
        "notion-session-create_page",
        "notion-session-insert",
        "notion-session-replace",
    ] {
        assert!(!tools.approved_read(tool(&catalog, write)), "{write}");
    }
}

/// The tools that change something are the ones a request that writes is asked about once, at the start (`Agent::offer_tool_grant`): the
/// three that create, add and take back what the run wrote, and not the reads, which ask nothing.
#[test]
fn the_notion_tools_that_create_add_or_change_are_the_ones_that_write() {
    let (tools, catalog, _) = session_tools();
    for write in [
        "notion-session-create_page",
        "notion-session-insert",
        "notion-session-replace",
    ] {
        assert!(tools.writes(tool(&catalog, write)), "{write}");
    }
    for read in [
        "notion-session-page",
        "notion-session-query",
        "notion-session-search",
    ] {
        assert!(!tools.writes(tool(&catalog, read)), "{read}");
    }
}

#[test]
fn a_tool_of_a_run_with_no_session_is_unavailable() {
    let (without, _) = Tools::catalog(None).unwrap();
    let stray = Tool {
        id: "notion-session-page".into(),
        title: "Notion · read a page".into(),
        description: String::new(),
        kind: ResourceKind::App,
        reaches: Vec::new(),
    };
    assert!(!without.approved_read(&stray));
    let error = without
        .call(&stray, json!({"page_id": "x", "view": "markdown"}))
        .unwrap_err();
    assert!(error.contains("no connected profile"), "{error}");
}

#[test]
fn a_pages_markdown_comes_as_it_is_after_its_fields() {
    let reply = json!({
        "page_id": "p", "title": "Plan", "url": "https://www.notion.so/p", "blocks": 3, "truncated": false,
        "markdown": "# Plan\n\n| A | B |\n|---|---|\n| \"x\" | y |\n",
    });
    let text = present(&reply).unwrap();
    let (head, body) = text.split_once("\n\nMarkdown of the page:\n").unwrap();
    // The fields are JSON without the body, and the body has no escapes.
    let fields: serde_json::Value = serde_json::from_str(head).unwrap();
    assert_eq!(fields["title"], "Plan");
    assert!(fields.get("markdown").is_none());
    assert_eq!(body, "# Plan\n\n| A | B |\n|---|---|\n| \"x\" | y |\n");
}

#[test]
fn an_answer_with_no_markdown_is_its_fields_and_a_long_readback_is_kept_whole() {
    let plain = json!({"results": [{"id": "a", "title": "T"}], "next_cursor": null});
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&present(&plain).unwrap()).unwrap(),
        plain
    );
    let long = "word ".repeat(1000);
    let write = json!({"page_id": "p", "verified": true, "issues": [], "readback": {"title": "T", "markdown": long, "tables": 1, "links": 2}});
    let text = present(&write).unwrap();
    let fields: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(fields["verified"], true);
    assert_eq!(fields["readback"]["tables"], 1);
    assert_eq!(fields["readback"]["markdown"], write["readback"]["markdown"]);
}

const PAGE: &str = "01234567-89ab-cdef-0123-456789abcdef";

/// What Notion's page chunk holds for a page with a paragraph and a table, in the newer envelope.
fn chunk() -> String {
    let record = |value: serde_json::Value| json!({"value": {"value": value, "role": "editor"}});
    json!({"recordMap": {"block": {
        PAGE: record(json!({"id": PAGE, "type": "page", "alive": true,
            "properties": {"title": [["Task list"]]},
            "content": ["11111111-0000-0000-0000-000000000001", "11111111-0000-0000-0000-000000000002"]})),
        "11111111-0000-0000-0000-000000000001": record(json!({"id": "11111111-0000-0000-0000-000000000001",
            "type": "text", "alive": true, "parent_id": PAGE, "properties": {"title": [["Prices: "], ["see ", [["a", "https://example.com/p"]]]]}})),
        "11111111-0000-0000-0000-000000000002": record(json!({"id": "11111111-0000-0000-0000-000000000002",
            "type": "table", "alive": true, "parent_id": PAGE,
            "format": {"table_block_column_order": ["c1", "c2"], "table_block_column_header": true},
            "content": ["22222222-0000-0000-0000-000000000001", "22222222-0000-0000-0000-000000000002"]})),
        "22222222-0000-0000-0000-000000000001": record(json!({"id": "22222222-0000-0000-0000-000000000001",
            "type": "table_row", "alive": true, "properties": {"c1": [["Item"]], "c2": [["Price"]]}})),
        "22222222-0000-0000-0000-000000000002": record(json!({"id": "22222222-0000-0000-0000-000000000002",
            "type": "table_row", "alive": true, "properties": {"c1": [["Neo"]], "c2": [["$699"]]}})),
    }}})
    .to_string()
}

/// A window that answers each session call with `(status, text)` for its path, and tells the paths it was asked.
fn window(
    calls: mpsc::Receiver<Event>,
    answer: impl Fn(&str) -> (u64, String) + Send + 'static,
) -> thread::JoinHandle<Vec<String>> {
    thread::spawn(move || {
        let mut paths = Vec::new();
        while let Ok(Event::Session(call, reply)) = calls.recv() {
            paths.push(call.path().to_owned());
            let (status, text) = answer(call.path());
            let value = json!({"result": {"type": "object", "value": {"status": status, "ok": status < 300, "text": text, "cut": false}}});
            let _ = reply.send(Ok(value));
        }
        paths
    })
}

fn quick_tools() -> (Tools, Vec<Tool>, mpsc::Receiver<Event>) {
    let (events, calls) = mpsc::channel();
    let channel = Arc::new(Channel::new(events, Arc::default(), "https://app.notion.com").quick());
    let (mut tools, mut catalog) = Tools::catalog(None).unwrap();
    catalog.extend(tools.with_notion_session(channel));
    (tools, catalog, calls)
}

#[test]
fn a_page_is_read_in_one_call_through_the_hidden_page_from_its_link() {
    let (tools, catalog, calls) = quick_tools();
    let window = window(calls, |_| (200, chunk()));
    let text = tools
        .call(
            tool(&catalog, "notion-session-page"),
            json!({"page_id": format!("https://www.notion.so/Task-list-{}", PAGE.replace('-', "")), "view": "markdown"}),
        )
        .unwrap();
    let (head, body) = text.split_once("\n\nMarkdown of the page:\n").expect(&text);
    assert!(head.contains("\"title\": \"Task list\""), "{head}");
    // The text keeps its link and the table is a real table, in the page's own order.
    assert!(
        body.contains("Prices: [see ](https://example.com/p)"),
        "{body}"
    );
    assert!(
        body.contains("| Item | Price |") && body.contains("| Neo | $699 |"),
        "{body}"
    );
    drop(tools);
    assert_eq!(
        window.join().unwrap(),
        ["/api/v3/loadPageChunk"],
        "one call for the whole page"
    );
}

#[test]
fn a_signed_out_browser_is_told_to_the_run_as_that_and_nothing_else_is_called() {
    let (tools, catalog, calls) = quick_tools();
    let window = window(calls, |_| (401, r#"{"name":"UnauthorizedError"}"#.into()));
    let error = tools
        .call(
            tool(&catalog, "notion-session-search"),
            json!({"query": "plan"}),
        )
        .unwrap_err();
    assert!(
        error.contains("signed out") && error.contains("need_person"),
        "{error}"
    );
    drop(tools);
    assert_eq!(window.join().unwrap().len(), 1);
}
