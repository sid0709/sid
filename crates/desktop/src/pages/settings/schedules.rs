//! Settings > Agent > Scheduled tasks: the tasks a profile keeps (a prompt, when it runs, the sites
//! it may use) with Run now, Pause, Edit and Delete; its reminders, which Sid tells the person at
//! their time and never runs (docs/full-agent-harness.md §4.6); what waits for the person's
//! approval; and the runs that came of them, each with what it found. Run state is read from the
//! profile's file as the page is drawn, as the Runs page reads its folder.

use std::path::Path;

use browser_core::{
    Moment, Repeat, RunRecord, RunStatus, Schedule, ScheduleKind, ScheduleState, Weekday, clip_text,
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
        &sheet(
            "Add",
            "New scheduled task",
            "",
            &edit_form(None, now, ScheduleKind::Task),
            None,
        ),
    );
    rows.push_str(&row(
        "Add a reminder",
        "Sid tells you at its time, in a notification and on Full Agent's Today. A reminder runs nothing.",
        &sheet(
            "Add",
            "New reminder",
            "",
            &edit_form(None, now, ScheduleKind::Reminder),
            None,
        ),
    ));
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
        .map(run_row)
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
    let kind = if task.is_reminder() {
        t("Reminder").to_owned()
    } else {
        String::new()
    };
    let detail = [kind, when, task.sites.join(", "), next]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let controls = [
        // A reminder is told at its time and never runs.
        if running || task.is_reminder() {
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
            if task.is_reminder() {
                "Edit reminder"
            } else {
                "Edit scheduled task"
            },
            "",
            &edit_form(Some(task), now, task.kind),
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

/// The form that adds a task or a reminder (`kind`), or edits one. A reminder has no sites.
fn edit_form(task: Option<&Schedule>, now: Moment, kind_of: ScheduleKind) -> String {
    let blank = Schedule {
        id: String::new(),
        name: String::new(),
        prompt: String::new(),
        repeat: Repeat::Daily { hour: 9, minute: 0 },
        paused: false,
        since: now,
        sites: Vec::new(),
        kind: kind_of,
    };
    let reminder = kind_of == ScheduleKind::Reminder;
    let (asked, example) = if reminder {
        ("What should Sid remind you of?", "Renew the passport")
    } else {
        (
            "What should the agent do?",
            "Check the weather in Seoul and tell me if I need an umbrella.",
        )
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
    let sites = if reminder {
        String::new()
    } else {
        labelled(
            t("Sites it may use, one a line"),
            &format!(
                r#"<textarea class="field" name="sites" rows="3" maxlength="1000" aria-label="{}" placeholder="{}">{}</textarea>"#,
                esc(t("Sites it may use, one a line")),
                esc(t("weather.example")),
                esc(&task.sites.join("\n")),
            ),
        )
    };
    let fields = [
        hidden("id", &task.id),
        hidden("kind", if reminder { "reminder" } else { "task" }),
        labelled(
            t("Name"),
            &input("name", "Name", &task.name, "Morning weather"),
        ),
        labelled(
            t(asked),
            &format!(
                r#"<textarea class="field" name="prompt" rows="4" maxlength="2000" aria-label="{}" placeholder="{}">{}</textarea>"#,
                esc(t(asked)),
                esc(t(example)),
                esc(&task.prompt),
            ),
        ),
        sites,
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
mod tests;
