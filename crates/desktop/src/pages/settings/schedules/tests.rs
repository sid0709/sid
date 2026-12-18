use browser_core::{Approval, Profile};

use super::*;

fn at(day: u8, hour: u8, minute: u8) -> Moment {
    Moment::new(2026, 12, day, hour, minute).unwrap()
}

fn task(id: &str, repeat: Repeat) -> Schedule {
    Schedule {
        id: id.into(),
        name: "Weather".into(),
        prompt: "Is it raining <b>now</b>?".into(),
        repeat,
        paused: false,
        since: at(1, 0, 0),
        sites: vec!["weather.example".into()],
        kind: browser_core::ScheduleKind::Task,
    }
}

fn snapshot(tasks: Vec<Schedule>) -> PageSnapshot {
    let mut snap =
        crate::pages::snapshot::snapshot(&Profile::default(), false, "Me", "", false, true);
    snap.preferences.agent.schedules = tasks;
    snap
}

#[test]
fn the_page_lists_tasks_with_their_time_sites_and_next_run() {
    let snap = snapshot(vec![task(
        "a",
        Repeat::Weekdays {
            hour: 8,
            minute: 30,
        },
    )]);
    let html = page_at(&snap, &ScheduleState::default(), at(6, 12, 0));
    assert!(html.contains("Scheduled tasks"), "{html}");
    assert!(html.contains("Weekdays at 08:30"), "{html}");
    assert!(html.contains("weather.example"), "{html}");
    // Sunday noon: the next weekday morning is Monday the 7th.
    assert!(html.contains("Next: 2026-12-07 08:30"), "{html}");
    assert!(html.contains("schedule-run"), "{html}");
    assert!(html.contains("a:pause"), "{html}");
    // The prompt a person wrote is data: it is escaped wherever it is shown.
    assert!(
        html.contains("Is it raining &lt;b&gt;now&lt;/b&gt;?"),
        "{html}"
    );
    assert!(!html.contains("<b>now</b>"));
}

#[test]
fn a_paused_task_says_so_and_offers_resume() {
    let mut paused = task("a", Repeat::Daily { hour: 7, minute: 0 });
    paused.paused = true;
    let html = page_at(
        &snapshot(vec![paused]),
        &ScheduleState::default(),
        at(6, 12, 0),
    );
    assert!(html.contains("Paused"), "{html}");
    assert!(html.contains("a:resume"), "{html}");
    assert!(!html.contains("Next:"), "{html}");
}

#[test]
fn what_waits_for_approval_is_shown_with_its_three_buttons() {
    let mut state = ScheduleState::default();
    state.pending.push(Approval {
        id: "r#1".into(),
        run: "a@2026-12-06 08:30".into(),
        schedule: "a".into(),
        title: "Weather".into(),
        what: "Click a button".into(),
        detail: "button “Buy <now>”".into(),
        page: "https://shop.example/".into(),
        asked: at(6, 8, 31),
    });
    let html = page_at(
        &snapshot(vec![task(
            "a",
            Repeat::Daily {
                hour: 8,
                minute: 30,
            },
        )]),
        &state,
        at(6, 8, 31),
    );
    assert!(html.contains("Waiting for your approval"), "{html}");
    assert!(html.contains("Allow once"), "{html}");
    assert!(html.contains("schedule-allow"), "{html}");
    assert!(html.contains("schedule-skip"), "{html}");
    assert!(html.contains("schedule-stop"), "{html}");
    assert!(html.contains("Buy &lt;now&gt;"), "{html}");
}

#[test]
fn runs_are_listed_newest_first_and_link_to_their_steps() {
    let mut state = ScheduleState::default();
    let mut done = RunRecord::started("a", "Weather", at(5, 8, 30), at(5, 8, 30));
    done.folder = "20261205-083001-abcd".into();
    done.finish(RunStatus::Completed, "No rain today.", at(5, 8, 33));
    state.push(done);
    state.push(RunRecord::missed(
        "a",
        "Weather",
        at(4, 8, 30),
        2,
        at(5, 7, 0),
    ));
    let html = page_at(&snapshot(vec![]), &state, at(6, 12, 0));
    assert!(html.contains("Recent scheduled runs"), "{html}");
    assert!(html.contains("Missed 2 times"), "{html}");
    assert!(html.contains("No rain today."), "{html}");
    assert!(
        html.contains("sid://settings/system/runs?run=20261205-083001-abcd"),
        "{html}"
    );
    let missed = html.find("Missed 2 times").unwrap();
    let completed = html.find("No rain today.").unwrap();
    assert!(missed < completed, "newest first");
}

#[test]
fn a_private_window_and_a_profile_with_ai_off_show_no_tasks() {
    let mut snap = snapshot(vec![]);
    snap.guest = true;
    assert!(page(&snap).is_empty());
    let mut snap = snapshot(vec![]);
    snap.preferences.ai_off = true;
    assert!(page(&snap).is_empty());
}

#[test]
fn the_page_is_in_korean_for_every_part_of_it() {
    let mut state = ScheduleState::default();
    state.pending.push(Approval {
        id: "r#1".into(),
        run: "a@2026-12-06 08:30".into(),
        schedule: "a".into(),
        title: "Weather".into(),
        what: "Click a button".into(),
        detail: "button “Buy”".into(),
        page: "https://shop.example/".into(),
        asked: at(6, 8, 31),
    });
    for (index, status) in [
        RunStatus::Running,
        RunStatus::Waiting,
        RunStatus::Completed,
        RunStatus::Failed,
        RunStatus::Stopped,
    ]
    .into_iter()
    .enumerate()
    {
        let mut record =
            RunRecord::started("a", "Weather", at(1 + index as u8, 8, 30), at(1, 8, 30));
        record.status = status;
        state.push(record);
    }
    state.push(RunRecord::missed(
        "a",
        "Weather",
        at(4, 8, 30),
        1,
        at(5, 7, 0),
    ));
    state.push(RunRecord::missed(
        "a",
        "Weather",
        at(4, 8, 30),
        3,
        at(5, 7, 0),
    ));
    let days = (1 << Weekday::Monday.index()) | (1 << Weekday::Sunday.index());
    let mut paused = task(
        "p",
        Repeat::Weekly {
            days,
            hour: 7,
            minute: 0,
        },
    );
    paused.paused = true;
    let snap = snapshot(vec![
        task(
            "a",
            Repeat::Daily {
                hour: 8,
                minute: 30,
            },
        ),
        task("b", Repeat::Weekdays { hour: 9, minute: 0 }),
        task("c", Repeat::Once { at: at(9, 15, 0) }),
        paused,
    ]);
    let (html, missing) =
        crate::locale::testing::drawn_in(true, || page_at(&snap, &state, at(6, 12, 0)));
    assert!(missing.is_empty(), "no Korean for: {missing:?}");
    assert!(html.contains("예약된 작업"), "{html}");
    assert!(html.contains("매일 08:30"), "{html}");
    assert!(html.contains("평일 09:00"), "{html}");
    assert!(html.contains("월, 일 07:00"), "{html}");
    assert!(html.contains("일시중지됨"), "{html}");
    assert!(html.contains("3번 놓침"), "{html}");
    assert!(html.contains("버튼 클릭"), "{html}");
}

#[test]
fn weekly_days_are_named() {
    let days = (1 << Weekday::Monday.index()) | (1 << Weekday::Friday.index());
    assert_eq!(
        describe(&Repeat::Weekly {
            days,
            hour: 7,
            minute: 5
        }),
        "Mon, Fri at 07:05"
    );
    assert_eq!(
        describe(&Repeat::Once { at: at(8, 15, 0) }),
        "Once on 2026-12-08 at 15:00"
    );
}

#[test]
fn a_reminder_is_listed_as_one_with_no_run_now_and_its_form_asks_no_site() {
    let mut reminder = task("r", Repeat::Daily { hour: 9, minute: 0 });
    reminder.kind = browser_core::ScheduleKind::Reminder;
    reminder.sites.clear();
    let html = page_at(
        &snapshot(vec![reminder]),
        &ScheduleState::default(),
        at(6, 12, 0),
    );
    assert!(html.contains("Reminder · Every day at 09:00"), "{html}");
    assert!(
        !html.contains("schedule-run"),
        "a reminder never runs: {html}"
    );
    assert!(html.contains("Edit reminder"), "{html}");
    assert!(html.contains("Add a reminder"), "{html}");
    assert!(html.contains(r#"name="kind" value="reminder""#), "{html}");
}
