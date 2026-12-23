//! What a line of a run is, noted beside its words: how it is known, that the record's words are the same with it and
//! without it, and that a chat on disk opens in this build, in one from before and in one to come.

use gpui::{App, TestAppContext};
use serde::Deserialize;
use sid_harness::{
    milestones::{Milestones, State},
    mission::Change,
    resource::ResourceEvent,
    task::Milestone,
};

use super::*;
use crate::{
    locale::{t, testing::drawn_in},
    sidebar::{
        Sidebar,
        saved::{self, Kept},
        timer::How,
    },
};

/// `act` done in a panel with no window round it, with Sid's screens in English.
pub(in crate::sidebar) fn in_a_panel<R>(act: impl FnOnce(&mut Sidebar, &mut App) -> R) -> R {
    TestAppContext::single().update(|cx| {
        let mut sidebar = Sidebar::new(cx);
        drawn_in(false, || act(&mut sidebar, cx)).0
    })
}

/// Tells the panel what a run tells, as the window hears it: what the line is beside the change that says it.
pub(in crate::sidebar) fn hear(sidebar: &mut Sidebar, told: Told, cx: &mut App) {
    let change = told.change(sidebar.leg());
    sidebar.telling = Work::of(&Event::Told(told));
    show(sidebar, change, cx);
    sidebar.telling = None;
}

/// A change that no run told.
pub(in crate::sidebar) fn show(sidebar: &mut Sidebar, change: Change, cx: &mut App) {
    let mission = sidebar.mission.clone();
    let event = sidebar.missions.record(&mission, change);
    sidebar.show(&event.expect("the chat has a mission").change, cx);
}

/// A run begins, with the window's own first line.
pub(in crate::sidebar) fn begin(sidebar: &mut Sidebar, cx: &mut App) {
    let goal = "Find a desk lamp under $80".to_owned();
    show(sidebar, Change::Begun { goal }, cx);
    sidebar.begin_task();
    let text = t("Looking at the current tab").to_owned();
    show(sidebar, Change::Step { text }, cx);
}

pub(in crate::sidebar) fn finished(text: &str) -> Change {
    Change::Finished {
        answered: true,
        text: text.into(),
        sources: Vec::new(),
    }
}

pub(in crate::sidebar) fn used(
    kind: ResourceKind,
    title: &str,
    status: ResourceStatus,
) -> ResourceEvent {
    ResourceEvent {
        run_id: "r1".into(),
        step: 1,
        sequence: 1,
        kind,
        id: title.to_lowercase(),
        title: title.into(),
        status,
        purpose: None,
        related: None,
    }
}

pub(in crate::sidebar) fn plan(states: &[(&str, State)]) -> Milestones {
    let stages: Vec<_> = states
        .iter()
        .map(|(title, _)| Milestone {
            title: (*title).into(),
            ..Milestone::default()
        })
        .collect();
    let mut plan = Milestones::of(&stages);
    for (item, (_, state)) in plan.items.iter_mut().zip(states) {
        item.state = *state;
    }
    plan
}

/// The lines of the record that have a kind, each with it.
fn kinds(sidebar: &Sidebar) -> Vec<(&str, Work)> {
    let line = |entry: &'_ Entry| match entry {
        Entry::Worked { text, kind } => Some((text.clone(), kind.clone())),
        _ => None,
    };
    let lines = sidebar.transcript.iter().filter_map(line);
    lines
        .map(|(text, kind)| (&*Box::leak(text.into_boxed_str()), kind))
        .collect()
}

#[test]
fn what_a_run_says_what_it_does_and_where_it_is_are_told_apart() {
    let progress = |text: &str| Work::of(&Event::Told(Told::Progress(text.into())));
    let action = |text: &str| Work::of(&Event::Told(Told::Action(text.into())));
    assert_eq!(progress("Opening the list of lamps"), Some(Work::Said));
    assert_eq!(action("Scrolling"), Some(Work::Did));
    // The three lines that every run says alike, in the language of the screens: the words the harness is given.
    for korean in [false, true] {
        let (kinds, untold) = drawn_in(korean, || {
            STATES.map(|state| (progress(t(state)), action(t(state))))
        });
        assert_eq!(untold, Vec::<&str>::new());
        for kinds in kinds {
            assert_eq!(kinds, (Some(Work::State), Some(Work::Did)));
        }
    }
    // What leaves no line of words has no kind.
    assert_eq!(Work::of(&Event::Told(Told::Resumed)), None);
    assert_eq!(
        Work::of(&Event::Finished(Ok("Writing a reply".into()))),
        None
    );
}

#[test]
fn the_record_keeps_what_each_line_of_a_run_was() {
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        let resources = vec![
            used(ResourceKind::Skill, "Shopping", ResourceStatus::Opened),
            used(ResourceKind::App, "Mail", ResourceStatus::Failed),
        ];
        hear(sidebar, Told::Resources(resources), cx);
        hear(sidebar, Told::Progress("Opening the list".into()), cx);
        hear(sidebar, Told::Action("Opening a page".into()), cx);
        hear(
            sidebar,
            Told::Progress("Waiting for the page to load".into()),
            cx,
        );
        let use_of = |resource, title: &str, status| Work::Used {
            resource,
            title: title.into(),
            status,
        };
        assert_eq!(
            kinds(sidebar),
            [
                ("Looking at the current tab", Work::Start),
                (
                    "Shopping · Opened",
                    use_of(ResourceKind::Skill, "Shopping", ResourceStatus::Opened)
                ),
                (
                    "Mail · Failed",
                    use_of(ResourceKind::App, "Mail", ResourceStatus::Failed)
                ),
                ("Opening the list", Work::Said),
                ("Opening a page", Work::Did),
                ("Waiting for the page to load", Work::State),
            ]
        );
        // The window's own words are no line of the run's work.
        show(sidebar, Change::TakenOver, cx);
        assert!(matches!(
            sidebar.transcript.last(),
            Some(Entry::Activity(_))
        ));
    });
}

#[test]
fn what_a_run_tells_of_its_work_does_not_take_the_chat_to_its_end() {
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        let skill = used(ResourceKind::Skill, "Shopping", ResourceStatus::Opened);
        hear(sidebar, Told::Resources(vec![skill]), cx);
        hear(sidebar, Told::Progress("Opening the list".into()), cx);
        hear(sidebar, Told::Action("Opening a page".into()), cx);
        let (text, detail) = ("A blue desk lamp".into(), String::new());
        hear(sidebar, Told::Note { text, detail }, cx);
        // The window's own word, a word of the person's, and the end with its answer.
        show(sidebar, Change::TakenOver, cx);
        let text = "Blue, please".into();
        show(sidebar, Change::Said { text }, cx);
        show(sidebar, finished("The second one."), cx);
        let moves: Vec<_> = sidebar
            .transcript
            .iter()
            .map(Entry::is_for_the_person)
            .collect();
        assert_eq!(
            moves,
            [
                true, false, false, false, false, false, true, true, true, true
            ]
        );
    });
}

#[test]
fn a_line_with_a_kind_is_read_as_one_without() {
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        // The same words twice in a row are one line, whoever told them.
        let words = "Opening a page";
        for _ in 0..2 {
            hear(sidebar, Told::Action(words.into()), cx);
            sidebar.append(Entry::Activity(words.into()));
        }
        hear(sidebar, Told::Progress(words.into()), cx);
        assert_eq!(sidebar.transcript.len(), 3);
        assert_eq!(sidebar.last_line().as_deref(), Some(words));
        assert!(
            sidebar
                .conversation_text()
                .ends_with("- Opening a page\n\n")
        );
        assert_eq!(sidebar.transcript[2].copyable(), None);
        // An answer that the last line has told is not told again.
        show(sidebar, finished(words), cx);
        assert!(matches!(
            sidebar.transcript[2..],
            [Entry::Worked { .. }, Entry::Took { .. }]
        ));
    });
}

#[test]
fn a_task_ends_with_the_stages_of_its_own_plan() {
    let stages = |sidebar: &Sidebar| match sidebar.transcript.last() {
        Some(Entry::Took { stages, .. }) => stages.clone(),
        _ => panic!("the task has ended"),
    };
    in_a_panel(|sidebar, cx| {
        begin(sidebar, cx);
        let first = plan(&[("Find lamps", State::Now), ("Compare them", State::Waiting)]);
        hear(sidebar, Told::Plan(first), cx);
        let last = plan(&[("Find lamps", State::Done), ("Compare them", State::Now)]);
        hear(sidebar, Told::Plan(last), cx);
        show(sidebar, finished("The second one."), cx);
        let told = stages(sidebar);
        let told: Vec<_> = told.iter().map(|s| (s.title.as_str(), s.state)).collect();
        assert_eq!(
            told,
            [("Find lamps", State::Done), ("Compare them", State::Now)]
        );
        // The mission still has that plan. The next run was told none, so it has none.
        begin(sidebar, cx);
        show(sidebar, finished("The third one."), cx);
        assert_eq!(stages(sidebar), []);
        let mission = sidebar.missions.snapshot(&sidebar.mission).unwrap();
        assert!(mission.plan.is_some());
    });
}

/// An entry of a chat's file as Sid 2.16.5 reads one.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
enum Before {
    User {
        text: String,
    },
    Activity {
        text: String,
    },
    Reply {
        text: String,
    },
    Took {
        millis: u64,
        #[serde(default)]
        how: How,
        #[serde(default)]
        cost: f64,
    },
}

/// A chat with a kind of every sort and a plan, in the file this build writes.
fn written(folder: &std::path::Path) -> serde_json::Value {
    in_a_panel(|sidebar, cx| {
        sidebar.keep_in(Some(folder.to_owned()));
        begin(sidebar, cx);
        let skill = used(ResourceKind::Skill, "Shopping", ResourceStatus::Opened);
        hear(sidebar, Told::Resources(vec![skill]), cx);
        hear(sidebar, Told::Progress("Opening the list".into()), cx);
        hear(sidebar, Told::Action("Opening a page".into()), cx);
        hear(sidebar, Told::Progress("Writing a reply".into()), cx);
        let done = plan(&[("Find lamps", State::Done), ("Compare them", State::Failed)]);
        hear(sidebar, Told::Plan(done), cx);
        sidebar.say("Logs saved");
        show(sidebar, finished("The second one."), cx);
    });
    let [chat] = &saved::list(folder)[..] else {
        panic!("one chat is kept");
    };
    let file = folder.join(format!("{}.json", chat.id));
    serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
}

#[test]
fn a_chat_on_disk_keeps_the_kinds_and_the_plan() {
    let folder = tempfile::tempdir().unwrap();
    let chat = written(folder.path());
    let kinds: Vec<_> = chat["entries"].as_array().unwrap().iter().collect();
    let line = |text: &str, kind: serde_json::Value| serde_json::json!({"t": "activity", "text": text, "kind": kind});
    assert_eq!(
        kinds[1..7],
        [
            &line("Looking at the current tab", "start".into()),
            &line(
                "Shopping · Opened",
                serde_json::json!({"used": {"resource": "skill", "title": "Shopping", "status": "opened"}})
            ),
            &line("Opening the list", "said".into()),
            &line("Opening a page", "did".into()),
            &line("Writing a reply", "state".into()),
            // The window's own words have none.
            &serde_json::json!({"t": "activity", "text": "Logs saved"}),
        ]
    );
    assert_eq!(
        kinds[8]["stages"],
        serde_json::json!([
            {"title": "Find lamps", "state": "done"},
            {"title": "Compare them", "state": "failed"},
        ])
    );
    // And it is taken up again with them.
    in_a_panel(|sidebar, _| {
        sidebar.keep_in(Some(folder.path().to_owned()));
        sidebar.restore_chat(&chat["id"].as_str().unwrap().to_owned());
        assert_eq!(self::kinds(sidebar).len(), 5);
        assert_eq!(self::kinds(sidebar)[2], ("Opening the list", Work::Said));
        assert!(matches!(
            sidebar.transcript.last(),
            Some(Entry::Took { stages, .. }) if stages.len() == 2
        ));
    });
}

#[test]
fn a_build_from_before_reads_the_same_entries_from_it() {
    let folder = tempfile::tempdir().unwrap();
    let chat = written(folder.path());
    let line = |text: &str| Before::Activity { text: text.into() };
    let mut entries: Vec<Before> = serde_json::from_value(chat["entries"].clone()).unwrap();
    let Some(Before::Took { how, cost, .. }) = entries.pop() else {
        panic!("the task has ended");
    };
    assert_eq!((how, cost), (How::Done, 0.));
    assert_eq!(
        entries,
        [
            Before::User {
                text: "Find a desk lamp under $80".into()
            },
            line("Looking at the current tab"),
            line("Shopping · Opened"),
            line("Opening the list"),
            line("Opening a page"),
            line("Writing a reply"),
            line("Logs saved"),
            Before::Reply {
                text: "The second one.".into()
            },
        ]
    );
}

#[test]
fn what_a_later_build_writes_of_the_look_never_keeps_a_chat_from_opening() {
    let entry = |json: &str| {
        serde_json::from_str::<Kept>(json)
            .expect("the chat opens")
            .entry()
    };
    for kind in [
        r#""dreamt""#,
        r#"{"used":{"resource":"moon"}}"#,
        "7",
        "null",
    ] {
        let line = entry(&format!(
            r#"{{"t":"activity","text":"Opening a page","kind":{kind}}}"#
        ));
        assert!(matches!(line, Entry::Activity(text) if text == "Opening a page"));
    }
    let took = entry(
        r#"{"t":"took","millis":900,"how":"stopped","stages":[{"title":"Find lamps","state":"dreamt"}]}"#,
    );
    assert!(matches!(
        took,
        Entry::Took { millis: 900, how: How::Stopped, stages, .. } if stages.is_empty()
    ));
}
