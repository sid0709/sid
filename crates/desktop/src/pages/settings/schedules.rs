//! Settings > Agent > Scheduled tasks: the tasks a profile keeps (a prompt, when it runs, the sites
//! it may use) with Run now, Pause, Edit and Delete; what waits for the person's approval; and the
//! runs that came of them, each with what it found. Run state is read from the profile's file
//! as the page is drawn, as the Runs page reads its folder.

use std::path::Path;

use browser_core::{
    Moment, Repeat, RunRecord, RunStatus, Schedule, ScheduleState, Weekday, clip_text,
};

use super::{PageSnapshot, controls::*, esc};
use crate::{locale::t, pages::operations::time_text};

const BACK: &str = "agent";
/// Runs listed under the tasks.
const RECENT: usize = 10;

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest || snap.preferences.ai_off {
        return String::new();
    }
    let state = if snap.profile_path.is_empty() {
        ScheduleState::default()
    } else {
        ScheduleState::read(&Path::new(&snap.profile_path).join(crate::app::schedules::STATE_FILE))
    };
    let now = crate::app::schedules::now();
    page_at(snap, &state, now)
}

fn page_at(snap: &PageSnapshot, state: &ScheduleState, now: Moment) -> String {
    let tasks = &snap.preferences.agent.schedules;
    let mut rows = row(
        "Add a scheduled task",
        "Choose what the agent should do, when, and the sites it may use.",
        &sheet("Add", "New scheduled task", "", &edit_form(None, now), None),
    );
    for task in tasks {
        rows.push_str(&task_row(task, state, now));
    }
    let mut html = group(
        "Scheduled tasks",
        "Run a prompt by itself at a set time while Sid is open. A task reads pages and follows links on its own, on the sites you name. Anything that clicks a button, types or sends waits for your approval here. Tasks never run in private windows, and one that could not start within 10 minutes of its time is reported as missed and skipped.",
        &rows,
    );
    if !state.pending.is_empty() {
        let waiting: String = state
            .pending
            .iter()
            .map(|approval| {
                let what = crate::locale::message(approval.what.clone());
                let detail = [
                    what.as_str(),
                    approval.detail.as_str(),
                    approval.page.as_str(),
                ]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
                row(
                    data(&approval.title),
                    data(&detail),
                    &format!(
                        r#"<div class="form-controls">{}{}{}</div>"#,
                        submit("schedule-allow", &approval.id, BACK, "Allow once"),
                        submit("schedule-skip", &approval.id, BACK, "Skip"),
                        submit("schedule-stop", &approval.run, BACK, "Stop the task"),
                    ),
                )
            })
            .collect();
        html = group(
            "Waiting for your approval",
            "These tasks are paused until you decide. Allow runs that one action; Skip refuses it and the task goes on.",
            &waiting,
        ) + &html;
    }
    let recent: String = state
        .history
        .iter()
        .rev()
        .take(RECENT)
        .map(|record| run_row(record))
        .collect();
    if !recent.is_empty() {
        html.push_str(&group("Recent scheduled runs", "", &recent));
    }
    html
}

fn task_row(task: &Schedule, state: &ScheduleState, now: Moment) -> String {
    let fired = state.fired.get(&task.id).copied();
    let running = state.is_running(&task.id);
    let when = describe(&task.repeat);
    let next = if task.paused {
        t("Paused").to_owned()
    } else if task.is_finished(fired) {
        t("Done").to_owned()
    } else {
        task.next(now, fired).map_or_else(
            || t("Not scheduled").to_owned(),
            |next| crate::locale::phrase("Next: {}", &[&next]),
        )
    };
    let detail = [when, task.sites.join(", "), next]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let controls = [
        if running {
            String::new()
        } else {
            submit("schedule-run", &task.id, BACK, "Run now")
        },
        if task.paused {
            submit(
                "schedule-pause",
                &format!("{}:resume", task.id),
                BACK,
                "Resume",
            )
        } else {
            submit(
                "schedule-pause",
                &format!("{}:pause", task.id),
                BACK,
                "Pause",
            )
        },
        sheet(
            "Edit",
            "Edit scheduled task",
            "",
            &edit_form(Some(task), now),
            Some("pencil"),
        ),
        icon_submit("schedule-delete", &task.id, BACK, "Delete", "trash", false),
    ]
    .concat();
    row(
        data(&task.title()),
        data(&detail),
        &format!(r#"<div class="form-controls">{controls}</div>"#),
    )
}

fn run_row(record: &RunRecord) -> String {
    let status = match record.status {
        RunStatus::Running => t("Running").to_owned(),
        RunStatus::Waiting => t("Waiting for your approval").to_owned(),
        RunStatus::Completed => t("Completed").to_owned(),
        RunStatus::Failed => t("Failed").to_owned(),
        RunStatus::Stopped => t("Stopped").to_owned(),
        RunStatus::Missed if record.count > 1 => {
            crate::locale::phrase("Missed {} times", &[&record.count])
        }
        RunStatus::Missed => t("Missed").to_owned(),
    };
    let summary = clip_text(&record.summary.replace('\n', " "), 160);
    let detail = [status, record.occurrence.to_string(), summary]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    if record.folder.is_empty() {
        row(data(&record.title), data(&detail), "")
    } else {
        row_link(
            data(&record.title),
            data(&detail),
            &format!("sid://settings/system/runs?run={}", record.folder),
        )
    }
}

/// How often a task runs, in words.
pub(super) fn describe(repeat: &Repeat) -> String {
    let (hour, minute) = repeat.time();
    let time = time_text(hour, minute);
    match repeat {
        Repeat::Once { at } => crate::locale::phrase(
            "Once on {} at {}",
            &[&crate::pages::operations::date_text(*at), &time],
        ),
        Repeat::Daily { .. } => crate::locale::phrase("Every day at {}", &[&time]),
        Repeat::Weekdays { .. } => crate::locale::phrase("Weekdays at {}", &[&time]),
        Repeat::Weekly { days, .. } => {
            let names: Vec<&str> = Weekday::ALL
                .into_iter()
                .filter(|day| days & (1 << day.index()) != 0)
                .map(day_name)
                .collect();
            crate::locale::phrase("{} at {}", &[&names.join(", "), &time])
        }
    }
}

fn day_name(day: Weekday) -> &'static str {
    match day {
        Weekday::Monday => t("Mon"),
        Weekday::Tuesday => t("Tue"),
        Weekday::Wednesday => t("Wed"),
        Weekday::Thursday => t("Thu"),
        Weekday::Friday => t("Fri"),
        Weekday::Saturday => t("Sat"),
        Weekday::Sunday => t("Sun"),
    }
}

/// A labelled field of the form.
fn labelled(label: &str, control: &str) -> String {
    format!(
        r#"<label style="display:flex;flex-direction:column;gap:4px;margin:10px 0"><span>{}</span>{control}</label>"#,
        esc(label)
    )
}

/// The form that adds a task, or edits one.
fn edit_form(task: Option<&Schedule>, now: Moment) -> String {
    let blank = Schedule {
        id: String::new(),
        name: String::new(),
        prompt: String::new(),
        repeat: Repeat::Daily { hour: 9, minute: 0 },
        paused: false,
        since: now,
        sites: Vec::new(),
    };
    let task = task.unwrap_or(&blank);
    let (kind, date) = match task.repeat {
        Repeat::Once { at } => ("once", crate::pages::operations::date_text(at)),
        Repeat::Daily { .. } => ("daily", String::new()),
        Repeat::Weekdays { .. } => ("weekdays", String::new()),
        Repeat::Weekly { .. } => ("weekly", String::new()),
    };
    let (hour, minute) = task.repeat.time();
    let kinds = [
        ("daily", "Every day"),
        ("weekdays", "Weekdays"),
        ("weekly", "Certain days of the week"),
        ("once", "Once"),
    ];
    let days: String = Weekday::ALL
        .into_iter()
        .map(|day| {
            format!(
                r#"<label style="margin-right:12px"><input type="checkbox" name="day_{}" value="on" {}> {}</label>"#,
                day.key(),
                if task.repeat.includes(day) && kind == "weekly" {
                    "checked"
                } else {
                    ""
                },
                esc(day_name(day)),
            )
        })
        .collect();
    let date_now = if date.is_empty() {
        crate::pages::operations::date_text(now)
    } else {
        date
    };
    let fields = [
        hidden("id", &task.id),
        labelled(
            t("Name"),
            &input("name", "Name", &task.name, "Morning weather"),
        ),
        labelled(
            t("What should the agent do?"),
            &format!(
                r#"<textarea class="field" name="prompt" rows="4" maxlength="2000" aria-label="{}" placeholder="{}">{}</textarea>"#,
                esc(t("What should the agent do?")),
                esc(t("Check the weather in Seoul and tell me if I need an umbrella.")),
                esc(&task.prompt),
            ),
        ),
        labelled(
            t("Sites it may use, one a line"),
            &format!(
                r#"<textarea class="field" name="sites" rows="3" maxlength="1000" aria-label="{}" placeholder="{}">{}</textarea>"#,
                esc(t("Sites it may use, one a line")),
                esc(t("weather.example")),
                esc(&task.sites.join("\n")),
            ),
        ),
        labelled(
            t("How often"),
            &select("repeat", "How often", &kinds, kind),
        ),
        labelled(
            t("At"),
            &format!(
                r#"<input class="field" type="time" name="time" value="{}" aria-label="{}" required>"#,
                time_text(hour, minute),
                esc(t("At")),
            ),
        ),
        labelled(
            t("On the days"),
            &format!(r#"<span>{days}</span>"#),
        ),
        labelled(
            t("On the date (for Once)"),
            &format!(
                r#"<input class="field" type="date" name="date" value="{}" aria-label="{}">"#,
                esc(&date_now),
                esc(t("On the date (for Once)")),
            ),
        ),
    ]
    .concat();
    format!(
        r#"<form method="post" action="{}"><!--sid-form-token-->{fields}<div class="sheet-actions">{}<button class="button primary">{}</button></div></form>"#,
        esc(&action("schedule-save", BACK)),
        cancel_button(),
        esc(t("Save")),
    )
}

#[cfg(test)]
mod tests {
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
}
