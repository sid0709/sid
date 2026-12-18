//! You and the Agent's scheduled tasks and reminders: the actions waiting for approval, each task
//! with Run now, Pause or Resume, Edit (a sheet: its name, prompt, sites, how often, the time, the
//! days and the date) and Delete, and the recent runs. As the page draws them
//! (`pages/settings/schedules.rs`).

use std::path::Path;

use browser_core::{
    Moment, Repeat, RunRecord, RunStatus, Schedule, ScheduleKind, ScheduleState, Weekday, clip_text,
};
use design_tokens::control;
use design_ui::{Checkbox, Labeled};
use gpui::{AnyElement, ClickEvent, Context, SharedString, div, prelude::*, px};

use super::super::{
    Look,
    forms::{icon_button, primary_button, sheet as sheet_over},
    parts::{button, card, group, link_row, plain, row},
    wire::{close_sheet, form_field, go, open_sheet, pick_menu, send_form, set},
};
use crate::{
    locale::{phrase, t},
    pages::{
        PageSnapshot,
        settings_shared::{date_text, describe, time_text},
    },
    window::{BrowserWindow, SettingsForm},
};

/// The sheet that edits a task or reminder: its kind and id after this, as `task:id`.
const EDIT: &str = "schedule-edit:";
/// The most recent runs listed.
const RECENT: usize = 10;

/// The day's field in the form, as the page names it.
fn day_field(day: Weekday) -> &'static str {
    [
        "day_mon", "day_tue", "day_wed", "day_thu", "day_fri", "day_sat", "day_sun",
    ][usize::from(day.index())]
}

fn day_name(day: Weekday) -> &'static str {
    t(["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][usize::from(day.index())])
}

/// What the schedules' state file holds, and the minute it is now.
fn state_of(snap: &PageSnapshot) -> ScheduleState {
    if snap.profile_path.is_empty() {
        ScheduleState::default()
    } else {
        ScheduleState::read(&Path::new(&snap.profile_path).join(crate::app::schedules::STATE_FILE))
    }
}

pub(super) fn render(
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Vec<AnyElement> {
    if snap.guest || snap.preferences.ai_off {
        return Vec::new();
    }
    let (tk, medium) = (look.tk, look.medium);
    let state = state_of(snap);
    let now = crate::app::schedules::now();
    let mut groups = Vec::new();
    if !state.pending.is_empty() {
        let rows = state
            .pending
            .iter()
            .enumerate()
            .map(|(index, approval)| {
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
                let controls = vec![
                    button(
                        tk,
                        medium,
                        ("schedule-allow", index),
                        t("Allow once"),
                        set(cx, "schedule-allow", approval.id.clone()),
                    )
                    .into_any_element(),
                    button(
                        tk,
                        medium,
                        ("schedule-skip", index),
                        t("Skip"),
                        set(cx, "schedule-skip", approval.id.clone()),
                    )
                    .into_any_element(),
                    button(
                        tk,
                        medium,
                        ("schedule-stop", index),
                        t("Stop the task"),
                        set(cx, "schedule-stop", approval.run.clone()),
                    )
                    .into_any_element(),
                ];
                row(
                    tk,
                    medium,
                    approval.title.clone(),
                    Some(detail.into()),
                    controls,
                )
            })
            .collect();
        groups.push(
            group(
                tk,
                t("Waiting for your approval"),
                t("These tasks are paused until you decide. Allow runs that one action; Skip refuses it and the task goes on."),
                card(tk, rows),
            )
            .into_any_element(),
        );
    }
    let mut rows = vec![
        row(
            tk,
            medium,
            t("Add a scheduled task"),
            Some(t("Choose what the agent should do, when, and the sites it may use.").into()),
            vec![button(tk, medium, "schedule-add-task", t("Add"), open_sheet(cx, format!("{EDIT}task:"))).into_any_element()],
        ),
        row(
            tk,
            medium,
            t("Add a reminder"),
            Some(t("Sid tells you at its time, in a notification and on Full Agent's Today. A reminder runs nothing.").into()),
            vec![button(tk, medium, "schedule-add-reminder", t("Add"), open_sheet(cx, format!("{EDIT}reminder:"))).into_any_element()],
        ),
    ];
    for (index, task) in snap.preferences.agent.schedules.iter().enumerate() {
        rows.push(task_row(index, task, &state, now, look, cx));
    }
    groups.push(
        group(
            tk,
            t("Scheduled tasks"),
            t("Run a prompt by itself at a set time while Sid is open. A task reads pages and follows links on its own, on the sites you name. Anything that clicks a button, types or sends waits for your approval here. Tasks never run in private windows, and one that could not start within 10 minutes of its time is reported as missed and skipped."),
            card(tk, rows),
        )
        .into_any_element(),
    );
    let recent: Vec<AnyElement> = state
        .history
        .iter()
        .rev()
        .take(RECENT)
        .enumerate()
        .map(|(index, record)| run_row(index, record, look, cx))
        .collect();
    if !recent.is_empty() {
        groups.push(group(tk, t("Recent scheduled runs"), "", card(tk, recent)).into_any_element());
    }
    groups
}

fn task_row(
    index: usize,
    task: &Schedule,
    state: &ScheduleState,
    now: Moment,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let fired = state.fired.get(&task.id).copied();
    let running = state.is_running(&task.id);
    let next = if task.paused {
        t("Paused").to_owned()
    } else if task.is_finished(fired) {
        t("Done").to_owned()
    } else {
        task.next(now, fired).map_or_else(
            || t("Not scheduled").to_owned(),
            |next| phrase("Next: {}", &[&next]),
        )
    };
    let kind = if task.is_reminder() {
        t("Reminder").to_owned()
    } else {
        String::new()
    };
    let detail = [kind, describe(&task.repeat), task.sites.join(", "), next]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let mut controls = Vec::new();
    if !running && !task.is_reminder() {
        controls.push(
            button(
                tk,
                medium,
                ("schedule-run", index),
                t("Run now"),
                set(cx, "schedule-run", task.id.clone()),
            )
            .into_any_element(),
        );
    }
    let (label, toggle) = if task.paused {
        ("Resume", "resume")
    } else {
        ("Pause", "pause")
    };
    controls.push(
        button(
            tk,
            medium,
            ("schedule-pause", index),
            t(label),
            set(cx, "schedule-pause", format!("{}:{toggle}", task.id)),
        )
        .into_any_element(),
    );
    let kind_key = if task.is_reminder() {
        "reminder"
    } else {
        "task"
    };
    controls.push(
        icon_button(
            tk,
            ("schedule-edit", index),
            "pencil",
            open_sheet(cx, format!("{EDIT}{kind_key}:{}", task.id)),
        )
        .into_any_element(),
    );
    controls.push(
        icon_button(
            tk,
            ("schedule-delete", index),
            "trash",
            set(cx, "schedule-delete", task.id.clone()),
        )
        .into_any_element(),
    );
    row(tk, medium, task.title(), Some(detail.into()), controls)
}

fn run_row(
    index: usize,
    record: &RunRecord,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let status = match record.status {
        RunStatus::Running => t("Running").to_owned(),
        RunStatus::Waiting => t("Waiting for your approval").to_owned(),
        RunStatus::Completed => t("Completed").to_owned(),
        RunStatus::Failed => t("Failed").to_owned(),
        RunStatus::Stopped => t("Stopped").to_owned(),
        RunStatus::Missed if record.count > 1 => phrase("Missed {} times", &[&record.count]),
        RunStatus::Missed => t("Missed").to_owned(),
    };
    let summary = clip_text(&record.summary.replace('\n', " "), 160);
    let detail: SharedString = [status, record.occurrence.to_string(), summary]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
        .into();
    if record.folder.is_empty() {
        return row(
            look.tk,
            look.medium,
            record.title.clone(),
            Some(detail),
            Vec::new(),
        );
    }
    link_row(
        look.tk,
        look.medium,
        ("schedule-run-record", index),
        (record.title.clone().into(), Some(detail)),
        None,
        go(
            cx,
            format!("sid://settings/system/runs?run={}", record.folder),
        ),
    )
}

/// The sheet that edits a task or reminder, or adds one, when it is the sheet open.
pub(super) fn sheet(
    open: &SharedString,
    snap: &PageSnapshot,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> Option<AnyElement> {
    let (kind_key, id) = open.strip_prefix(EDIT)?.split_once(':')?;
    let kind = if kind_key == "reminder" {
        ScheduleKind::Reminder
    } else {
        ScheduleKind::Task
    };
    let task = snap
        .preferences
        .agent
        .schedules
        .iter()
        .find(|task| task.id == id);
    Some(edit_sheet(task, kind, look, cx))
}

fn edit_sheet(
    task: Option<&Schedule>,
    kind: ScheduleKind,
    look: &Look,
    cx: &Context<BrowserWindow>,
) -> AnyElement {
    let (tk, medium) = (look.tk, look.medium);
    let now = crate::app::schedules::now();
    let reminder = kind == ScheduleKind::Reminder;
    let blank = Schedule {
        id: String::new(),
        name: String::new(),
        prompt: String::new(),
        repeat: Repeat::Daily { hour: 9, minute: 0 },
        paused: false,
        since: now,
        sites: Vec::new(),
        kind,
    };
    let task = task.unwrap_or(&blank);
    let (repeat, date) = match task.repeat {
        Repeat::Once { at } => ("once", date_text(at)),
        Repeat::Daily { .. } => ("daily", date_text(now)),
        Repeat::Weekdays { .. } => ("weekdays", date_text(now)),
        Repeat::Weekly { .. } => ("weekly", date_text(now)),
    };
    let (hour, minute) = task.repeat.time();
    let form_id = format!(
        "schedule-save:{}:{}",
        if reminder { "reminder" } else { "task" },
        task.id
    );
    let picks = &look.browser.settings_fields;
    let repeat = picks
        .pick(&form_id, "repeat")
        .map_or_else(|| repeat.to_owned(), |value| value.to_string());
    let ticked = |day: Weekday| {
        picks.pick(&form_id, day_field(day)).map_or(
            task.repeat.includes(day) && matches!(task.repeat, Repeat::Weekly { .. }),
            |value| value.as_ref() == "on",
        )
    };
    let mut fixed: Vec<(&'static str, SharedString)> = vec![
        ("id", task.id.clone().into()),
        ("kind", if reminder { "reminder" } else { "task" }.into()),
        ("repeat", repeat.clone().into()),
    ];
    for day in Weekday::ALL {
        if ticked(day) {
            fixed.push((day_field(day), "on".into()));
        }
    }
    let mut fields = vec![
        ("name", SharedString::from(task.name.clone())),
        ("prompt", task.prompt.clone().into()),
        ("time", time_text(hour, minute).into()),
        ("date", date.into()),
    ];
    if !reminder {
        fields.push(("sites", task.sites.join("\n").into()));
    }
    let form = SettingsForm {
        id: form_id.clone().into(),
        key: "schedule-save",
        fixed,
        fields,
    };
    let (asked, example) = if reminder {
        ("What should Sid remind you of?", "Renew the passport")
    } else {
        (
            "What should the agent do?",
            "Check the weather in Seoul and tell me if I need an umbrella.",
        )
    };
    let wide = px(384.);
    let labeled = |label: &'static str, control: AnyElement| {
        Labeled::new(plain(tk), t(label), control).into_any_element()
    };
    let mut body = vec![
        labeled(
            "Name",
            form_field(look, cx, &form, ("name", "Morning weather", wide)),
        ),
        labeled(
            asked,
            form_field(look, cx, &form, ("prompt", t(example), wide)),
        ),
    ];
    if !reminder {
        body.push(labeled(
            "Sites it may use, one a line",
            form_field(look, cx, &form, ("sites", t("weather.example"), wide)),
        ));
    }
    let often = pick_menu(
        look,
        cx,
        (
            form_id.clone().into(),
            "repeat",
            SharedString::from(format!("{form_id}-repeat")),
        ),
        &[
            ("daily", "Every day"),
            ("weekdays", "Weekdays"),
            ("weekly", "Certain days of the week"),
            ("once", "Once"),
        ],
        &repeat,
    );
    body.push(labeled("How often", often.into_any_element()));
    body.push(labeled(
        "At",
        form_field(look, cx, &form, ("time", "09:00", px(96.))),
    ));
    let days = Weekday::ALL.into_iter().map(|day| {
        let on = ticked(day);
        let form_id = form_id.clone();
        let press = cx.listener(move |view, _: &ClickEvent, _, cx| {
            view.pick_settings_value(
                form_id.clone().into(),
                day_field(day),
                if on { "off" } else { "on" }.into(),
                cx,
            );
        });
        div()
            .flex()
            .items_center()
            .gap(control::LABEL_GAP)
            .child(
                Checkbox::new(
                    plain(tk),
                    SharedString::from(format!("schedule-{}", day.key())),
                    on,
                )
                .on_click(press),
            )
            .child(day_name(day))
    });
    body.push(labeled(
        "On the days",
        div()
            .flex()
            .flex_wrap()
            .gap(control::CHIP_GAP * 2.)
            .children(days)
            .into_any_element(),
    ));
    body.push(labeled(
        "On the date (for Once)",
        form_field(look, cx, &form, ("date", "2026-01-31", px(140.))),
    ));
    let title = match (reminder, task.id.is_empty()) {
        (true, true) => "New reminder",
        (true, false) => "Edit reminder",
        (false, true) => "New scheduled task",
        (false, false) => "Edit scheduled task",
    };
    let actions = vec![
        button(tk, medium, "sheet-cancel", t("Cancel"), close_sheet(cx)).into_any_element(),
        primary_button(tk, medium, "sheet-save", t("Save"), send_form(cx, &form))
            .into_any_element(),
    ];
    sheet_over(tk, (t(title).into(), None), body, actions).into_any_element()
}
