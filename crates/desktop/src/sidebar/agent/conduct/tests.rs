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
fn each_run_gets_a_folder_of_its_own_with_the_task() {
    let temp = tempfile::tempdir().unwrap();
    let (folder, name) = run_folder(temp.path(), "Find the hours").unwrap();
    assert_eq!(
        fs::read_to_string(folder.join("task.md")).unwrap(),
        "Find the hours"
    );
    assert_eq!(name.len(), "20261204-101500-abcd".len(), "{name}");
}

/// A tool of a service that writes where the request is about.
struct Writes;

impl sid_harness::tools::ToolPort for Writes {
    fn writes(&self, _: &Tool) -> bool {
        true
    }

    fn call(&self, _: &Tool, _: serde_json::Value) -> Result<String, String> {
        Ok(String::new())
    }
}

struct Quiet;

impl sid_harness::ports::Model for Quiet {
    fn complete(
        &self,
        _: sid_harness::ports::ModelRequest,
    ) -> Result<sid_harness::ports::ModelResponse, sid_harness::ports::Error> {
        Ok(sid_harness::ports::ModelResponse {
            content: r#"{"status":"working","message":"Reading.","actions":[]}"#.to_string(),
            ..Default::default()
        })
    }

    fn name(&self) -> &str {
        "quiet"
    }
}

/// A run held 15 minutes at its first write waited for a person who was at another task, and the request is read in 15 to 35 seconds, too
/// long to wait for before beginning: the run begins, and the request is told to it when it is read, with the question for what it writes
/// asked then and only once.
#[test]
fn a_request_read_while_the_run_went_on_is_told_to_it_and_the_question_for_its_writes_is_asked_once()
 {
    let (sent, got) = mpsc::channel();
    let mut journey = Journey::default();
    journey.sheet = Some(got);
    let mut task = Task::new("Do the task and write it up in my docs");
    task.tools = vec![Tool {
        id: "docs-insert".into(),
        title: "Docs · add to a page".into(),
        description: String::new(),
        kind: ResourceKind::App,
        reaches: vec!["docs.example".into()],
    }];
    let agent = sid_harness::run::Agent::new(Default::default(), Box::new(Quiet));
    let id = agent.start(task, Default::default());
    // Not read yet: nothing is told, and it is looked for again at the next look.
    assert!(journey.apply_sheet(&agent, &id, &Writes).is_none());
    assert!(journey.sheet.is_some());
    sent.send(Ok(sid_harness::intake::Sheet {
        start_url: Some("https://docs.example/".into()),
        requirements: vec!["The closing line is at the top of the record page".into()],
        writes: true,
        ..Default::default()
    }))
    .unwrap();
    let offer = journey
        .apply_sheet(&agent, &id, &Writes)
        .expect("the request writes with a tool that reaches the site");
    assert_eq!(offer.grants, vec!["docs-insert"]);
    assert!(journey.sheet.is_none());
    assert!(journey.apply_sheet(&agent, &id, &Writes).is_none());

    // A request that only reads asks nothing, and one that could not be read leaves the run as it was.
    for read in [
        Ok(sid_harness::intake::Sheet::default()),
        Err("the request could not be understood".to_string()),
    ] {
        let (sent, got) = mpsc::channel();
        let mut journey = Journey::default();
        journey.sheet = Some(got);
        let mut task = Task::new("Read my plan in my docs");
        task.tools = vec![Tool {
            id: "docs-insert".into(),
            title: "Docs · add to a page".into(),
            description: String::new(),
            kind: ResourceKind::App,
            reaches: vec!["docs.example".into()],
        }];
        let id = agent.start(task, Default::default());
        sent.send(read).unwrap();
        assert!(journey.apply_sheet(&agent, &id, &Writes).is_none());
        assert!(journey.sheet.is_none());
    }
    // A reading that stopped is not waited for again.
    let (sent, got) = mpsc::channel::<Result<sid_harness::intake::Sheet, String>>();
    let mut journey = Journey::default();
    journey.sheet = Some(got);
    drop(sent);
    assert!(journey.apply_sheet(&agent, &id, &Writes).is_none());
    assert!(journey.sheet.is_none());
}

/// The page the person has open as they ask is the one Sid's tab strip shows, with nothing asked of
/// the page (Chromium's history went unanswered on web pages), and only a web page counts.
#[test]
fn the_page_in_view_is_the_tab_strips_and_only_a_web_page_counts() {
    let answered = |current: &str| {
        let (events, window) = mpsc::channel();
        let current = current.to_owned();
        let page = thread::spawn(move || {
            let Ok(Event::TabState(reply)) = window.recv() else {
                panic!("the tab as the tab strip shows it")
            };
            let _ = reply.send(Ok(serde_json::json!({
                "address": current, "title": "Notes | Example", "canGoBack": true, "canGoForward": false
            })));
        });
        let seen = in_view(&events);
        page.join().unwrap();
        seen
    };
    assert_eq!(
        answered("https://app.example/p/Notes-12ab?view=1"),
        Some((
            "https://app.example/p/Notes-12ab?view=1".to_owned(),
            "Notes | Example".to_owned()
        ))
    );
    assert_eq!(answered("about:blank"), None);
    assert_eq!(answered("chrome://newtab/"), None);
}
