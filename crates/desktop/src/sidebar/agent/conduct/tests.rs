use std::fs;

use sid_harness::route::Routing;

use super::{history::history_budget, *};

#[test]
fn the_browser_is_told_the_conversation_only_when_the_message_belongs_to_it() {
    let routed = |refers_back: Option<f64>| Routing {
        route: Route::Act,
        weights: Default::default(),
        usage: Default::default(),
        latency: Default::default(),
        attempts: 1,
        refers_back,
        apps_offered: false,
        followed: false,
        deep: None,
    };
    assert_eq!(
        conversation_for_browser(Some(&routed(Some(0.9))), "record"),
        "record"
    );
    assert_eq!(
        conversation_for_browser(Some(&routed(Some(0.1))), "record"),
        ""
    );
    assert_eq!(
        conversation_for_browser(Some(&routed(None)), "record"),
        "record"
    );
    assert_eq!(conversation_for_browser(None, "record"), "record");
    assert_eq!(history_budget("openai/gpt-6-luna"), 30_000);
    assert_eq!(history_budget("anthropic/claude-opus-5-5"), 40_000);
    assert_eq!(history_budget("google/gemini-3-pro"), 80_000);
}

#[test]
fn the_router_is_offered_what_the_connected_apps_can_do() {
    let tool = |id: &str, kind, title: &str| Tool {
        id: id.into(),
        title: title.into(),
        description: "Does things".into(),
        kind,
        reaches: Vec::new(),
    };
    let lines = offer(&[
        tool("gmail-1", ResourceKind::App, "Gmail"),
        tool("calendar-1", ResourceKind::App, "Calendar"),
        tool("mcp-1-0", ResourceKind::Mcp, "Notes · search"),
    ]);
    assert_eq!(
        lines,
        [
            route::OFFER_MAIL.to_owned(),
            route::OFFER_CALENDAR.to_owned(),
            format!("Notes · search (Does things) {}", route::ASKS_FIRST),
        ]
    );
    assert!(offer(&[]).is_empty());
}

#[test]
fn the_signed_in_notion_session_is_offered_as_a_tool_that_asks_first_for_a_write() {
    let tool = |id: &str| Tool {
        id: id.into(),
        title: "Notion · read a page".into(),
        description: "Reads a page".into(),
        kind: ResourceKind::App,
        reaches: Vec::new(),
    };
    let lines = offer(&[tool("notion-session-page"), tool("notion-session-search")]);
    // One line for the session, however many tools it has, and it ends as a line that may change
    // something does: the router then offers the route to a request for exactly that.
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].contains("Notion") && lines[0].contains("no page opened"),
        "{lines:?}"
    );
    assert!(lines[0].ends_with(route::ASKS_FIRST), "{lines:?}");
    // An app tool that is not one the router knows offers nothing: the session is told by its id.
    assert_eq!(
        offer(&[tool("mcp-3-0")]).len(),
        0,
        "an App tool that is not a known app offers nothing"
    );
}

#[test]
fn each_run_gets_a_folder_of_its_own_with_the_task() {
    let temp = tempfile::tempdir().unwrap();
    let (folder, name) = run_folder(temp.path(), "Find the hours").unwrap();
    assert_eq!(
        fs::read_to_string(folder.join("task.md")).unwrap(),
        "Find the hours"
    );
    assert_eq!(name.len(), "20261204-101500-abcd".len(), "{name}");
}
