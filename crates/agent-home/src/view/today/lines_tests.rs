//! The words and buttons of the Today rail's lines (`lines.rs`).

use sid_harness::mission::agenda::{Item, Kind, LastHow, Section, Source};
use time::UtcOffset;

use super::{Act, actions, meta};
use crate::home::TodayAction;

const NOW: u64 = 1_797_296_400_000;
const MINUTE: u64 = 60_000;

fn seoul() -> UtcOffset {
    UtcOffset::from_hms(9, 0, 0).unwrap()
}

fn item(section: Section, source: Source, kind: Kind, at_ms: Option<u64>) -> Item {
    Item {
        section,
        source,
        kind,
        title: "Weather".into(),
        detail: String::new(),
        at_ms,
        ends_ms: None,
        more: 0,
    }
}

fn words(item: &Item) -> Vec<&'static str> {
    actions(item, NOW, seoul())
        .into_iter()
        .map(|(words, _, _)| words)
        .collect()
}

#[test]
fn each_line_offers_what_its_section_and_source_are_for() {
    let mission = || Source::Mission { id: "m".into() };
    let task = || Source::Task { id: "t".into() };
    let asked = item(
        Section::NeedsYou,
        mission(),
        Kind::Question,
        Some(NOW - 5 * MINUTE),
    );
    assert_eq!(words(&asked), ["Open"]);
    let taken = item(
        Section::NeedsYou,
        mission(),
        Kind::TakenOver,
        Some(NOW - MINUTE),
    );
    assert_eq!(words(&taken), ["Give back", "Open"]);
    assert_eq!(meta(&taken, NOW, seoul()), "You took the tab 1 min ago");
    let approval = item(
        Section::NeedsYou,
        Source::Approval {
            id: "a".into(),
            task: "t".into(),
        },
        Kind::Approval,
        Some(NOW),
    );
    assert_eq!(words(&approval), ["Allow", "Skip"]);
    let working = item(
        Section::Running,
        mission(),
        Kind::Working,
        Some(NOW - 12 * MINUTE),
    );
    assert_eq!(words(&working), ["Open", "Stop"]);
    let run = item(
        Section::Running,
        Source::TaskRun {
            task: "t".into(),
            run: "r".into(),
        },
        Kind::Working,
        Some(NOW),
    );
    assert_eq!(words(&run), ["Stop"]);
    let next = item(
        Section::Upcoming,
        task(),
        Kind::Scheduled,
        Some(NOW + 60 * MINUTE),
    );
    assert_eq!(words(&next), ["Run now"]);
    let paused = item(
        Section::Routines,
        task(),
        Kind::Task {
            paused: true,
            last: None,
        },
        None,
    );
    assert_eq!(words(&paused), ["Run now", "Resume"]);
    let mut event = item(
        Section::Upcoming,
        Source::Event { id: "e".into() },
        Kind::Event { all_day: false },
        Some(NOW + 300 * MINUTE),
    );
    event.title = "Design review".into();
    event.ends_ms = Some(NOW + 360 * MINUTE);
    let (_, act, _) = actions(&event, NOW, seoul()).remove(0);
    let Act::Prepare(goal) = act else {
        panic!("an event offers to prepare for it")
    };
    assert_eq!(
        goal,
        "Help me prepare for “Design review” (Today 3:00 PM – 4:00 PM)."
    );
    assert!(matches!(
        actions(&asked, NOW, seoul()).remove(0).1,
        Act::Do(TodayAction::Open)
    ));
}

#[test]
fn the_small_line_says_when() {
    let mut asked = item(
        Section::NeedsYou,
        Source::Mission { id: "m".into() },
        Kind::Question,
        Some(NOW - 5 * MINUTE),
    );
    asked.more = 1;
    assert_eq!(meta(&asked, NOW, seoul()), "Asked 5 min ago · 1 more");
    let working = item(
        Section::Running,
        Source::Mission { id: "m".into() },
        Kind::Working,
        Some(NOW - 12 * MINUTE),
    );
    assert_eq!(meta(&working, NOW, seoul()), "Working · 12 min");
    let task = Source::Task { id: "t".into() };
    let next = item(
        Section::Routines,
        task.clone(),
        Kind::Task {
            paused: false,
            last: Some(LastHow::Failed),
        },
        Some(NOW + 300 * MINUTE),
    );
    assert_eq!(
        meta(&next, NOW, seoul()),
        "Next Today 3:00 PM · last run failed"
    );
    let paused = item(
        Section::Routines,
        task,
        Kind::Task {
            paused: true,
            last: None,
        },
        None,
    );
    assert_eq!(meta(&paused, NOW, seoul()), "Paused");
}

#[test]
fn a_reminder_that_came_is_done_put_off_or_made_a_mission_and_one_to_come_says_when() {
    let id = || Source::Reminder { id: "r".into() };
    let mut came = item(
        Section::NeedsYou,
        id(),
        Kind::Reminder {
            snoozed: false,
            paused: false,
        },
        Some(NOW - 5 * MINUTE),
    );
    came.title = "Renew the passport".into();
    assert_eq!(
        words(&came),
        ["Done", "In 1 hour", "Tomorrow", "Make it a mission"]
    );
    let (_, act, _) = actions(&came, NOW, seoul()).remove(3);
    let Act::Prepare(goal) = act else {
        panic!("a reminder is made a mission in the prompt")
    };
    assert_eq!(goal, "Renew the passport");
    assert_eq!(meta(&came, NOW, seoul()), "Reminder · 5 min ago");
    let put_off = item(
        Section::Reminders,
        id(),
        Kind::Reminder {
            snoozed: true,
            paused: false,
        },
        Some(NOW + 300 * MINUTE),
    );
    assert_eq!(meta(&put_off, NOW, seoul()), "Snoozed until Today 3:00 PM");
    assert!(words(&put_off).is_empty());
    let next = item(
        Section::Reminders,
        id(),
        Kind::Reminder {
            snoozed: false,
            paused: false,
        },
        Some(NOW + 300 * MINUTE),
    );
    assert_eq!(meta(&next, NOW, seoul()), "Today 3:00 PM");
}
