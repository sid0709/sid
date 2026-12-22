//! A chat on disk: one that was written before opens with every line it had and is written as it was, and the next run
//! is told of the same thread (docs/agent-sidebar.md).

use std::{fs, path::Path};

use serde_json::{Value, json};
use sid_harness::{
    chat::Ending,
    thread::{Digest, Via},
};

use super::in_a_panel;
use crate::sidebar::{Entry, Sidebar, saved};

/// A chat with everything a file keeps, as Sid 2.16 writes one: what the panel showed, and the thread.
const CHAT: &str = r#"{
  "version": 1, "id": "1766400000-ab12", "started": 1766400000, "updated": 1766400180,
  "entries": [
    {"t": "user", "text": "Find a desk lamp under $80"},
    {"t": "activity", "text": "Looking at the current tab"},
    {"t": "note", "text": "Compare desk lamps and name the best",
     "detail": "Starting at https://lamps.example/\nDone when three lamps are compared"},
    {"t": "activity", "text": "Opening a page"},
    {"t": "reply", "text": "The second lamp is the best of the three."},
    {"t": "sources", "pages": [["Lamp two", "https://lamps.example/two"]]},
    {"t": "took", "millis": 83400, "how": "done", "cost": 0.125},
    {"t": "user", "text": "And a cheaper one?"},
    {"t": "reply", "text": "Stopped."},
    {"t": "took", "millis": 4200, "how": "stopped", "cost": 0.0}
  ],
  "lines": [
    {"v": 1, "ts": "2026-12-22T09:00:00Z", "run": "20261222-090000-ab12",
     "item": {"t": "user", "via": "chat", "text": "Find a desk lamp under $80"}},
    {"v": 1, "ts": "2026-12-22T09:00:40Z", "run": "20261222-090000-ab12",
     "item": {"t": "user", "via": "say", "text": "Brass if there is one"}},
    {"v": 1, "ts": "2026-12-22T09:01:23Z", "run": "20261222-090000-ab12",
     "item": {"t": "agent", "route": "browser", "by": "browser", "status": "done",
              "text": "The second lamp is the best of the three.",
              "page": {"url": "https://lamps.example/two", "title": "Lamp two"},
              "quotes": ["Lamp two, $64"], "assumed": [], "stop": null, "seconds": 83.4, "cost": 0.125}}
  ]
}"#;

const SHOWN: &str = "# Sid agent conversation

**You:** Find a desk lamp under $80

- Looking at the current tab

- Compare desk lamps and name the best
    Starting at https://lamps.example/
    Done when three lamps are compared

- Opening a page

**Sid:** The second lamp is the best of the three.

Sources:
- Lamp two https://lamps.example/two

- Task Done in 83.4 s, $0.12

**You:** And a cheaper one?

**Sid:** Stopped.

- Task Stopped in 4.2 s

";

fn file(folder: &Path, id: &str) -> std::path::PathBuf {
    folder.join(format!("{id}.json"))
}

/// Opens the one chat of `folder`, as a press on it in the list of earlier chats does.
fn open(sidebar: &mut Sidebar, folder: &Path) {
    sidebar.keep_in(Some(folder.to_owned()));
    let [chat] = sidebar.history.as_slice() else {
        panic!("the folder has one chat");
    };
    let id = chat.id.clone();
    sidebar.restore_chat(&id);
}

#[test]
fn a_chat_that_was_written_before_opens_and_is_written_as_it_was() {
    let folder = tempfile::tempdir().unwrap();
    let path = file(folder.path(), "1766400000-ab12");
    fs::write(&path, CHAT).unwrap();
    in_a_panel(|sidebar, _| {
        open(sidebar, folder.path());
        assert_eq!(sidebar.conversation_text(), SHOWN);
        sidebar.keep();
    });
    let mut before: Value = serde_json::from_str(CHAT).unwrap();
    let mut after: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    // Only when it last changed is another.
    for chat in [&mut before, &mut after] {
        chat["updated"] = json!(0);
    }
    assert_eq!(after, before);
}

#[test]
fn a_chat_from_before_costs_details_and_threads_were_kept_opens_too() {
    let old = r#"{"version":1,"id":"1765000000-cd34","started":1765000000,"updated":1765000050,
        "entries":[{"t":"user","text":"Open the docs"},{"t":"note","text":"Opened the page"},
        {"t":"reply","text":"Done."},{"t":"took","millis":900}]}"#;
    let folder = tempfile::tempdir().unwrap();
    fs::write(file(folder.path(), "1765000000-cd34"), old).unwrap();
    in_a_panel(|sidebar, _| {
        open(sidebar, folder.path());
        assert_eq!(
            sidebar.conversation_text(),
            "# Sid agent conversation

**You:** Open the docs

- Opened the page

**Sid:** Done.

- Task Done in 0.9 s

"
        );
        assert!(sidebar.chat.is_empty());
    });
}

#[test]
fn a_chat_taken_up_again_tells_the_next_run_the_same_thread() {
    let folder = tempfile::tempdir().unwrap();
    let (run, goal) = ("20261222-090000-ab12", "Find a desk lamp under $80");
    let (lines, told) = in_a_panel(|sidebar, _| {
        sidebar.keep_in(Some(folder.path().to_owned()));
        sidebar.chat.said(run, Via::Chat, goal);
        sidebar.append(Entry::User(goal.into()));
        // The lines of what the run does are the panel's, not the thread's.
        sidebar.append(Entry::Activity("Opening a page".into()));
        let picked = Digest {
            what: "1 lamp picked".into(),
            lines: vec!["Lamp two, $64".into()],
            ..Digest::default()
        };
        sidebar.chat.tool(run, "pick", json!({ "lamp": 2 }), picked);
        sidebar.chat.said(run, Via::Say, "Brass if there is one");
        let ending = Ending {
            route: Some("browser".into()),
            by: "browser",
            status: "need_person",
            text: "Shall I order it?".into(),
            page: ("https://lamps.example/two".into(), "Lamp two".into()),
            quotes: vec!["Lamp two, $64".into()],
            assumed: vec!["The hall is dark".into()],
            seconds: 83.4,
            cost: 0.125,
            ..Ending::default()
        };
        sidebar.chat.ended(run, ending);
        sidebar.append(Entry::Reply("Shall I order it?".into()));
        (sidebar.chat.snapshot(), sidebar.chat.render())
    });
    assert_eq!(lines.len(), 4);
    assert_eq!(told.waiting.as_deref(), Some("Shall I order it?"));
    in_a_panel(|sidebar, _| {
        open(sidebar, folder.path());
        assert_eq!(sidebar.chat.snapshot(), lines);
        assert_eq!(sidebar.chat.render(), told);
        assert_eq!(sidebar.run_names(), [run]);
    });
    assert_eq!(saved::list(folder.path()).len(), 1);
}
