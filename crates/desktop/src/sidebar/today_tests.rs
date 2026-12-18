//! What the Today rail is fed of the profile's scheduled tasks (`today.rs`): the next run on the clock, the run that
//! goes on, how the last one ended, and the actions that wait for a yes.

use browser_core::{
    Approval, Moment, Reminded, Repeat, RunRecord, RunStatus, Schedule, ScheduleKind, ScheduleState,
};
use sid_harness::mission::agenda::{LastHow, TaskRun};

use super::{feed, moment_ms, repeat_words};

/// Seoul's clock: nine hours ahead of UTC.
const SEOUL: i64 = 9 * 60 * 60;

fn at(day: u8, hour: u8, minute: u8) -> Moment {
    Moment::new(2026, 12, day, hour, minute).unwrap()
}

fn task(id: &str, repeat: Repeat) -> Schedule {
    Schedule {
        id: id.into(),
        name: format!("Task {id}"),
        prompt: "What is the weather in Seoul today?".into(),
        repeat,
        paused: false,
        since: at(1, 0, 0),
        sites: vec!["weather.example".into()],
        kind: ScheduleKind::Task,
    }
}

#[test]
fn a_minute_of_the_local_clock_is_its_moment_in_utc() {
    // Tuesday 15 December 2026, 10:00 in Seoul, is 01:00 UTC.
    assert_eq!(moment_ms(at(15, 10, 0), SEOUL), 1_797_296_400_000);
    assert_eq!(moment_ms(at(15, 1, 0), 0), 1_797_296_400_000);
}

#[test]
fn a_task_is_fed_with_its_next_run_the_run_that_goes_on_and_how_the_last_one_ended() {
    let now = at(15, 10, 0);
    let mut failed = RunRecord::started("weather", "Weather", at(14, 8, 0), at(14, 8, 0));
    failed.finish(RunStatus::Failed, "The site did not load.", at(14, 8, 5));
    let mut going = RunRecord::started("weather", "Weather", at(15, 8, 0), at(15, 9, 58));
    going.step("Opening weather.example");
    going.step("Reading the forecast");
    let state = ScheduleState {
        fired: [("weather".to_owned(), at(15, 8, 0))].into_iter().collect(),
        history: vec![failed, going.clone()],
        pending: vec![Approval {
            id: "a1".into(),
            run: going.id.clone(),
            schedule: "weather".into(),
            title: "Weather".into(),
            what: "Click".into(),
            detail: "Subscribe".into(),
            page: "https://weather.example/".into(),
            asked: at(15, 9, 59),
        }],
        reminded: Vec::new(),
    };
    let tasks = [
        task("weather", Repeat::Daily { hour: 8, minute: 0 }),
        Schedule {
            paused: true,
            ..task(
                "backup",
                Repeat::Weekdays {
                    hour: 18,
                    minute: 30,
                },
            )
        },
        // Not complete: no site to work on.
        Schedule {
            sites: Vec::new(),
            ..task("broken", Repeat::Daily { hour: 9, minute: 0 })
        },
    ];

    let fed = feed(&tasks, &state, now, SEOUL);

    assert_eq!(fed.tasks.len(), 2, "a task that cannot run is not fed");
    let weather = &fed.tasks[0];
    assert_eq!(weather.title, "Task weather");
    assert_eq!(weather.when, "Every day at 8:00 AM");
    // Today's run has been fired: the next is tomorrow at eight.
    assert_eq!(weather.next_ms, Some(moment_ms(at(16, 8, 0), SEOUL)));
    assert_eq!(
        weather.running,
        Some(TaskRun {
            run: going.id.clone(),
            since_ms: moment_ms(at(15, 9, 58), SEOUL),
            step: "Reading the forecast".into(),
        })
    );
    assert_eq!(weather.last, Some(LastHow::Failed));
    let backup = &fed.tasks[1];
    assert!(backup.paused);
    assert_eq!(backup.next_ms, None);
    assert_eq!(backup.when, "Weekdays at 6:30 PM");
    assert_eq!(fed.approvals.len(), 1);
    assert_eq!(fed.approvals[0].what, "Click · Subscribe");
    assert_eq!(fed.approvals[0].task, "weather");
    assert_eq!(fed.approvals[0].asked_ms, moment_ms(at(15, 9, 59), SEOUL));
}

#[test]
fn how_often_a_task_runs_in_words() {
    assert_eq!(
        repeat_words(&Repeat::Once { at: at(20, 0, 5) }),
        "Once on Dec 20 at 12:05 AM"
    );
    assert_eq!(
        repeat_words(&Repeat::Weekly {
            days: 0b000_0101,
            hour: 12,
            minute: 0
        }),
        "Mon, Wed at 12:00 PM"
    );
    assert_eq!(
        repeat_words(&Repeat::Weekdays { hour: 8, minute: 0 }),
        "Weekdays at 8:00 AM"
    );
}

#[test]
fn reminders_are_fed_apart_from_tasks_with_the_one_that_came_and_the_one_put_off() {
    let reminder = |id: &str, repeat| Schedule {
        sites: Vec::new(),
        kind: ScheduleKind::Reminder,
        ..task(id, repeat)
    };
    let tasks = [
        reminder("passport", Repeat::Once { at: at(18, 15, 0) }),
        reminder("water", Repeat::Daily { hour: 8, minute: 0 }),
        reminder("bank", Repeat::Daily { hour: 9, minute: 0 }),
    ];
    let state = ScheduleState {
        fired: [
            ("water".to_owned(), at(15, 8, 0)),
            ("bank".to_owned(), at(15, 9, 0)),
        ]
        .into_iter()
        .collect(),
        reminded: vec![
            Reminded {
                schedule: "water".into(),
                at: at(15, 8, 0),
                snoozed: None,
            },
            Reminded {
                schedule: "bank".into(),
                at: at(15, 9, 0),
                snoozed: Some(at(15, 11, 0)),
            },
        ],
        ..ScheduleState::default()
    };

    let fed = feed(&tasks, &state, at(15, 10, 0), SEOUL);

    assert!(fed.tasks.is_empty(), "a reminder is no task");
    assert_eq!(fed.reminders.len(), 3);
    let passport = &fed.reminders[0];
    assert_eq!(passport.when, "Once on Dec 18 at 3:00 PM");
    assert_eq!(passport.next_ms, Some(moment_ms(at(18, 15, 0), SEOUL)));
    assert_eq!((passport.due_ms, passport.snoozed_ms), (None, None));
    assert_eq!(
        fed.reminders[1].due_ms,
        Some(moment_ms(at(15, 8, 0), SEOUL))
    );
    assert_eq!(fed.reminders[2].due_ms, None);
    assert_eq!(
        fed.reminders[2].snoozed_ms,
        Some(moment_ms(at(15, 11, 0), SEOUL))
    );
}
