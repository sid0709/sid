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
fn each_run_gets_a_folder_of_its_own_with_the_task() {
    let temp = tempfile::tempdir().unwrap();
    let (folder, name) = run_folder(temp.path(), "Find the hours").unwrap();
    assert_eq!(
        fs::read_to_string(folder.join("task.md")).unwrap(),
        "Find the hours"
    );
    assert_eq!(name.len(), "20261204-101500-abcd".len(), "{name}");
}
