//! The record of a chat: what a run tells becomes the same lines, and everything that reads them (the log, the line a
//! task leaves behind, the Copy buttons) finds in them what it does today, however they are drawn
//! (docs/agent-sidebar.md).

use std::{path::PathBuf, sync::Arc};

use gpui::{App, RenderImage};
use sid_harness::{
    learn::Proposal,
    memories::{Kind, writer},
    milestones::Milestones,
    mission::{AskId, Change, DraftNote, MemoryLine, Source, Told},
    resource::{MemoryPurpose, ResourceEvent, ResourceKind, ResourceStatus},
    run::{Choice, Question},
    task::Milestone,
};

use super::{in_a_panel, record};
use crate::{
    clock,
    sidebar::{Entry, Sidebar, agent::Picture, saved::Kept},
};

const GOAL: &str = "Find a desk lamp under $80";
const ANSWER: &str = "The second lamp is the best of the three.";
const PAGE: &str = "https://lamps.example/two";

/// Tells the panel's chat what a run tells, as the window hears it.
fn tell(sidebar: &mut Sidebar, told: Told, cx: &mut App) {
    let change = told.change(sidebar.leg());
    record(sidebar, change, cx);
}

/// A run begins on `GOAL`, with the window's own first lines, as `begin_run` begins one.
fn begin(sidebar: &mut Sidebar, cx: &mut App) {
    sidebar.runs += 1;
    record(sidebar, Change::Begun { goal: GOAL.into() }, cx);
    for text in [
        "Reading 2 tabs given as reference",
        "Looking at the current tab",
    ] {
        record(sidebar, Change::Step { text: text.into() }, cx);
    }
}

fn finished(answered: bool, text: &str) -> Change {
    Change::Finished {
        answered,
        text: text.into(),
        sources: Vec::new(),
    }
}

fn understood() -> (String, String) {
    (
        "Compare desk lamps under $80 and name the best".into(),
        "Starting at https://lamps.example/\nDone when three lamps are compared".into(),
    )
}

fn checking() -> DraftNote {
    DraftNote::Checking {
        answer: "The second one.".into(),
        url: PAGE.into(),
        title: "Lamp two".into(),
    }
}

fn detail() -> Question {
    Question {
        id: "q2".into(),
        text: "Which postcode is it sent to?".into(),
        about: "Postcode".into(),
        ..Question::default()
    }
}

fn memory(text: &str) -> MemoryLine {
    MemoryLine {
        how: writer::How::Added,
        id: text.into(),
        kind: Kind::Preference,
        text: text.into(),
        undone: false,
    }
}

fn picture() -> Picture {
    let pixels = image::RgbaImage::new(1, 1);
    Picture {
        image: Arc::new(RenderImage::new([image::Frame::new(pixels)])),
        path: PathBuf::from("/pictures/lamp.png"),
    }
}

/// An entry as a chat's file holds it.
fn from_file(json: &str) -> Entry {
    serde_json::from_str::<Kept>(json).expect("kept").entry()
}

/// The words of the record, to be compared.
fn lines(sidebar: &Sidebar) -> Vec<&str> {
    fn words(entry: &Entry) -> Option<&str> {
        match entry {
            Entry::User(text)
            | Entry::Activity(text)
            | Entry::Reply(text)
            | Entry::Note { text, .. } => Some(text),
            _ => None,
        }
    }
    sidebar.transcript.iter().filter_map(words).collect()
}

#[test]
fn what_a_run_tells_becomes_the_same_lines_of_the_chat() {
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        let (text, detail_of) = understood();
        let note = Told::Note {
            text,
            detail: detail_of,
        };
        tell(sidebar, note, cx);
        // What holds the run up, and its plan, are no lines of the chat.
        tell(
            sidebar,
            Told::Status(Some("Waiting for the model".into())),
            cx,
        );
        assert_eq!(sidebar.status.as_deref(), Some("Waiting for the model"));
        tell(sidebar, Told::Status(None), cx);
        assert_eq!(sidebar.status, None);
        let stages = ["Find three lamps", "Compare them"].map(|title| Milestone {
            title: title.into(),
            ..Milestone::default()
        });
        tell(sidebar, Told::Plan(Milestones::of(&stages)), cx);
        // What it used is a line each, but for a memory it says what it was for.
        let used = |kind, id: &str, title: &str, status, purpose| ResourceEvent {
            run_id: "r1".into(),
            step: 1,
            sequence: 1,
            kind,
            id: id.into(),
            title: title.into(),
            status,
            purpose,
            related: None,
        };
        let used = vec![
            used(
                ResourceKind::Skill,
                "shopping",
                "Shopping",
                ResourceStatus::Opened,
                None,
            ),
            used(
                ResourceKind::App,
                clock::TOOL_ID,
                "get-current-time",
                ResourceStatus::Succeeded,
                None,
            ),
            used(
                ResourceKind::App,
                "mail",
                "Mail",
                ResourceStatus::Failed,
                None,
            ),
            used(
                ResourceKind::Memory,
                "m1",
                "Warm light",
                ResourceStatus::Opened,
                Some(MemoryPurpose::Choose),
            ),
        ];
        tell(sidebar, Told::Resources(used), cx);
        // The run's own words and the label of what it does are a line each, and one that comes twice in a row is one.
        tell(
            sidebar,
            Told::Progress("Opening the list of lamps".into()),
            cx,
        );
        tell(sidebar, Told::Action("Opening a page".into()), cx);
        for _ in 0..2 {
            tell(
                sidebar,
                Told::Progress("Waiting for the page to load".into()),
                cx,
            );
        }
        for _ in 0..2 {
            tell(
                sidebar,
                Told::Progress("Scrolling down the list".into()),
                cx,
            );
            tell(sidebar, Told::Action("Scrolling".into()), cx);
        }
        // A question waits beside the record, and its answer is a line of it.
        let which = Question {
            id: "q1".into(),
            text: "Brass or steel?".into(),
            options: vec![Choice::new("Brass"), Choice::new("Steel")],
            ..Question::default()
        };
        tell(sidebar, Told::Question(which.clone()), cx);
        assert_eq!(sidebar.questions, [which]);
        tell(sidebar, Told::Awaiting("q1".into()), cx);
        assert!(sidebar.waiting && sidebar.awaiting);
        let answer = |id: &str, said: &str, card: &str| Change::Answered {
            ask: AskId {
                leg: 1,
                id: id.into(),
            },
            said: said.into(),
            card: card.into(),
        };
        record(sidebar, answer("q1", "Brass", ""), cx);
        assert!(sidebar.questions.is_empty() && !sidebar.waiting && !sidebar.awaiting);
        // A question for a detail is a card of the record.
        tell(sidebar, Told::Question(detail()), cx);
        let kept = "Kept privately in your vault as Postcode.";
        record(sidebar, answer("q2", "Postcode: given privately", kept), cx);
        let small = "The small one, please".to_owned();
        record(sidebar, Change::Said { text: small }, cx);
        // The person's hand on the page, and the run's wait for it.
        record(sidebar, Change::TakenOver, cx);
        record(sidebar, Change::GivenBack, cx);
        tell(sidebar, Told::Paused("Sign in on the page.".into()), cx);
        assert!(sidebar.waiting && !sidebar.awaiting);
        tell(sidebar, Told::Resumed, cx);
        assert!(!sidebar.waiting);
        // A draft the page did not settle stays, with the page's own answer after it.
        tell(sidebar, Told::Draft(checking()), cx);
        tell(
            sidebar,
            Told::Draft(DraftNote::Settled { checked: false }),
            cx,
        );
        // A picture is shown once the window holds its image.
        let picture = picture();
        tell(sidebar, Told::Picture(picture.path.clone()), cx);
        sidebar.pictures.insert(picture.path.clone(), picture.image);
        tell(sidebar, Told::Picture(picture.path), cx);
        let source = Source {
            label: "Lamp two".into(),
            url: PAGE.into(),
        };
        let end = Change::Finished {
            answered: true,
            text: ANSWER.into(),
            sources: vec![source],
        };
        record(sidebar, end, cx);
        let memories = vec![memory("Prefers warm light")];
        record(sidebar, Change::Remembered { memories }, cx);
        let memory = "Prefers warm light".to_owned();
        record(sidebar, Change::Forgotten { memory }, cx);
        assert_eq!(
            sidebar.conversation_text(),
            "# Sid agent conversation

**You:** Find a desk lamp under $80

- Reading 2 tabs given as reference

- Looking at the current tab

- Compare desk lamps under $80 and name the best
    Starting at https://lamps.example/
    Done when three lamps are compared

- Shopping · Opened

- Current time · Succeeded

- Mail · Failed

- Opening the list of lamps

- Opening a page

- Waiting for the page to load

- Scrolling down the list

- Scrolling

- Scrolling down the list

- Scrolling

**You:** Brass

- Question (answered): Which postcode is it sent to?

**You:** Postcode: given privately

**You:** The small one, please

- You have the tab. Sid waits until you give it back.

- You gave the tab back to Sid.

**Sid:** Sign in on the page.

- Not confirmed on the page: the answer below is the page's.: The second one. (Lamp two https://lamps.example/two)

- A picture was made: /pictures/lamp.png

**Sid:** The second lamp is the best of the three.

Sources:
- Lamp two https://lamps.example/two

- Memory: Prefers warm light

"
        );
        // The next run is told of the thread, which the harness writes: nothing the panel shows goes into it.
        assert!(sidebar.chat.is_empty());
    });
}

#[test]
fn the_log_has_every_kind_of_entry_in_its_words() {
    in_a_panel(|sidebar, cx| {
        let (text, detail_of) = understood();
        sidebar.append(Entry::User(GOAL.into()));
        sidebar.append(Entry::Activity("Looking at the current tab".into()));
        sidebar.append(Entry::Note {
            text,
            detail: detail_of,
        });
        sidebar.append(Entry::Note {
            text: "A page did not open".into(),
            detail: String::new(),
        });
        sidebar.show_draft(&checking());
        sidebar.append(Entry::Picture(picture()));
        sidebar.append(Entry::NeedsKey { task: GOAL.into() });
        sidebar.add_ask(detail(), cx);
        let answer = |title: &str| Proposal {
            id: title.into(),
            kind: "answer".into(),
            title: title.into(),
            text: "For the hall".into(),
        };
        sidebar.add_offer(vec![answer("Why this lamp"), answer("Where it goes")]);
        sidebar.add_fact("Do you live in a flat?".into());
        let memories = vec![memory("Prefers warm light"), memory("Likes brass")];
        sidebar.append(Entry::Remembered(memories));
        sidebar.append(Entry::Reply(ANSWER.into()));
        sidebar.append(Entry::Sources(vec![
            ("Lamp two".into(), PAGE.into()),
            ("Lamps".into(), "https://lamps.example/".into()),
        ]));
        for took in [
            r#"{"t":"took","millis":83400,"how":"done","cost":0.125}"#,
            r#"{"t":"took","millis":900,"how":"stopped"}"#,
        ] {
            sidebar.append(from_file(took));
        }
        assert_eq!(
            sidebar.conversation_text(),
            "# Sid agent conversation

**You:** Find a desk lamp under $80

- Looking at the current tab

- Compare desk lamps under $80 and name the best
    Starting at https://lamps.example/
    Done when three lamps are compared

- A page did not open

- Checking it on the page…: The second one. (Lamp two https://lamps.example/two)

- A picture was made: /pictures/lamp.png

- Waiting for a model key to do: Find a desk lamp under $80

- Question (waiting for the person): Which postcode is it sent to?

- Offered to keep 2 answer(s) in the vault

- Yes or no (waiting for the person): Do you live in a flat?

- Memory: Prefers warm light · Likes brass

**Sid:** The second lamp is the best of the three.

Sources:
- Lamp two https://lamps.example/two
- Lamps https://lamps.example/

- Task Done in 83.4 s, $0.12

- Task Stopped in 0.9 s

"
        );
    });
}

#[test]
fn a_line_that_comes_twice_in_a_row_is_kept_once() {
    in_a_panel(|sidebar, _| {
        for text in ["Scrolling", "Scrolling", "Opening a page", "Scrolling"] {
            sidebar.append(Entry::Activity(text.into()));
        }
        assert_eq!(lines(sidebar), ["Scrolling", "Opening a page", "Scrolling"]);
        // Only a line of what a run does: what is said twice is there twice, and so is a note.
        for _ in 0..2 {
            sidebar.append(Entry::User("Again".into()));
        }
        for _ in 0..2 {
            sidebar.append(Entry::Note {
                text: "A page did not open".into(),
                detail: String::new(),
            });
        }
        assert_eq!(sidebar.transcript.len(), 7);
    });
}

#[test]
fn an_answer_the_chat_already_ends_with_is_not_told_again() {
    // The last line of the run was its answer.
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        tell(sidebar, Told::Progress("No lamp was found".into()), cx);
        let before = sidebar.transcript.len();
        record(sidebar, finished(false, "No lamp was found"), cx);
        assert_eq!(sidebar.transcript.len(), before);
    });
    // Why it stopped for the person is why it ended.
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        tell(sidebar, Told::Paused("Sign in on the page.".into()), cx);
        let before = sidebar.transcript.len();
        record(sidebar, finished(false, "Sign in on the page."), cx);
        assert_eq!(sidebar.transcript.len(), before);
    });
    // A draft its page confirmed takes the answer.
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        tell(sidebar, Told::Draft(checking()), cx);
        tell(
            sidebar,
            Told::Draft(DraftNote::Settled { checked: true }),
            cx,
        );
        let before = sidebar.transcript.len();
        record(sidebar, finished(true, ANSWER), cx);
        assert_eq!(sidebar.transcript.len(), before);
        let last = sidebar.transcript.last().and_then(Entry::copyable);
        assert_eq!(last, Some(ANSWER));
    });
}

#[test]
fn why_a_task_could_not_begin_is_the_last_thing_said_of_it() {
    in_a_panel(|sidebar, _| {
        assert_eq!(sidebar.last_line(), None);
        sidebar.append(Entry::User(GOAL.into()));
        assert_eq!(sidebar.last_line(), None);
        let busy = "This tab already has an agent task.";
        sidebar.append(Entry::Activity(busy.into()));
        // A note, a card and the pages of an answer are not it.
        sidebar.append(Entry::Note {
            text: "A page did not open".into(),
            detail: String::new(),
        });
        sidebar.append(Entry::NeedsKey { task: GOAL.into() });
        sidebar.append(Entry::Sources(Vec::new()));
        assert_eq!(sidebar.last_line().as_deref(), Some(busy));
        sidebar.append(Entry::Reply(ANSWER.into()));
        assert_eq!(sidebar.last_line().as_deref(), Some(ANSWER));
    });
}

#[test]
fn what_a_run_does_has_no_copy_button() {
    let doing = Entry::Activity("Scrolling".into());
    let (text, detail) = understood();
    let note = Entry::Note { text, detail };
    assert_eq!(doing.copyable(), None);
    assert_eq!(note.copyable(), None);
}
