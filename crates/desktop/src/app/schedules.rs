//! Scheduled tasks for the whole app: a timer that looks at each profile's tasks, the state they
//! leave in a file of their own in the profile's folder, and the mailbox the Settings pages and the
//! windows that host the runs talk through.
//!
//! The timer only starts a run in a window that already exists: it never opens one. A task whose
//! time comes while no window can host it waits, and once it is ten minutes late it is reported as
//! missed, once, and never run later (`browser_core::schedules_due`).

use std::{collections::HashMap, path::PathBuf, time::Duration};

use browser_core::{
    Approval, Moment, RunRecord, RunStatus, Schedule, ScheduleState, clip_text as clip,
    schedules_due,
};
use gpui::{App, Global, Timer};

use super::{Profiles, browser::profile_store, notifications};
use crate::{
    locale::{phrase, t},
    window::{StartError, local_now},
};

/// How often the tasks are looked at.
const TICK: Duration = Duration::from_secs(5);
/// The file of a profile's run state, in its folder.
pub(crate) const STATE_FILE: &str = "schedules.json";

/// One profile's run state, loaded when its first window asks for it.
struct Entry {
    path: PathBuf,
    state: ScheduleState,
}

impl Entry {
    fn save(&self) {
        if let Err(error) = self.state.write(&self.path) {
            eprintln!("Sid: could not keep the scheduled tasks' state: {error}");
        }
    }
}

/// What the owner decided on an action that waits, for the window that hosts the run to take.
struct Decision {
    profile: u64,
    approval: String,
    allow: bool,
}

#[derive(Default)]
pub(crate) struct Schedules {
    entries: HashMap<u64, Entry>,
    /// Tasks to run now, asked for in Settings: the profile and the task.
    run_now: Vec<(u64, String)>,
    decisions: Vec<Decision>,
    /// Runs the owner stopped: the profile and the run.
    stops: Vec<(u64, String)>,
}

impl Global for Schedules {}

/// The minute it is now by the clock on the wall.
pub(crate) fn now() -> Moment {
    let now = local_now();
    Moment::new(
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
    )
    .unwrap_or_default()
}

pub(super) fn start(cx: &mut App) {
    cx.set_global(Schedules::default());
    cx.spawn(async move |cx| {
        loop {
            Timer::after(TICK).await;
            if cx.update(tick).is_err() {
                break;
            }
        }
    })
    .detach();
}

impl Schedules {
    /// The run state of a profile, read (and settled: a run of an earlier Sid is over) the first
    /// time it is asked for.
    fn entry(&mut self, profile: u64, folder: PathBuf) -> &mut Entry {
        self.entries.entry(profile).or_insert_with(|| {
            let path = folder.join(STATE_FILE);
            let mut state = ScheduleState::read(&path);
            let before = state.clone();
            state.settle(now());
            let entry = Entry { path, state };
            if entry.state != before {
                entry.save();
            }
            entry
        })
    }
}

fn entry(cx: &mut App, profile: u64) -> &mut Entry {
    let folder = super::profile_folder(profile, cx);
    cx.global_mut::<Schedules>().entry(profile, folder)
}

// What the Settings pages ask.

/// Runs a task now, in the next window that can take it.
pub(crate) fn request_run(cx: &mut App, profile: u64, schedule: &str) {
    cx.global_mut::<Schedules>()
        .run_now
        .push((profile, schedule.to_owned()));
}

/// The owner's answer to an action that waits.
pub(crate) fn decide(cx: &mut App, profile: u64, approval: &str, allow: bool) {
    cx.global_mut::<Schedules>().decisions.push(Decision {
        profile,
        approval: approval.to_owned(),
        allow,
    });
}

/// The owner ends a run.
pub(crate) fn stop(cx: &mut App, profile: u64, run: &str) {
    cx.global_mut::<Schedules>()
        .stops
        .push((profile, run.to_owned()));
}

/// The run state of a profile as it is now: the runs that go on, how they ended, what waits for a yes. For the Full
/// Agent's Today rail.
pub(crate) fn state(cx: &mut App, profile: u64) -> ScheduleState {
    entry(cx, profile).state.clone()
}

/// The person is done with a reminder that came.
pub(crate) fn reminder_done(cx: &mut App, profile: u64, schedule: &str) {
    let entry = entry(cx, profile);
    if entry.state.reminder_done(schedule) {
        entry.save();
    }
}

/// Puts a reminder that came off: for an hour, or until nine tomorrow morning.
pub(crate) fn snooze(cx: &mut App, profile: u64, schedule: &str, tomorrow: bool) {
    let now = now();
    let until = if tomorrow {
        now.add_days(1).and_then(|day| day.at(9, 0))
    } else {
        Moment::from_unix((now.minutes() + 60) * 60, 0)
    };
    let Some(until) = until else {
        return;
    };
    let entry = entry(cx, profile);
    if entry.state.snooze(schedule, until) {
        entry.save();
    }
}

/// Tells the person a reminder came.
fn tell_reminder(task: &Schedule) {
    notifications::show("Sid", t("Reminder"), &clip(&task.prompt, 140), None);
}

// What the windows that host the runs say.

/// The answers waiting for the approvals `ids` of a profile, each taken once.
pub(crate) fn take_decisions(cx: &mut App, profile: u64, ids: &[String]) -> Vec<(String, bool)> {
    let schedules = cx.global_mut::<Schedules>();
    let mut taken = Vec::new();
    schedules.decisions.retain(|decision| {
        let mine = decision.profile == profile && ids.contains(&decision.approval);
        if mine {
            taken.push((decision.approval.clone(), decision.allow));
        }
        !mine
    });
    taken
}

/// Whether the owner stopped the run.
pub(crate) fn take_stop(cx: &mut App, profile: u64, run: &str) -> bool {
    let schedules = cx.global_mut::<Schedules>();
    let before = schedules.stops.len();
    schedules
        .stops
        .retain(|(owner, stopped)| !(*owner == profile && stopped == run));
    schedules.stops.len() != before
}

/// An action waits for the owner: kept, and the owner is told. False when too many wait.
pub(crate) fn ask(cx: &mut App, profile: u64, approval: Approval) -> bool {
    let title = approval.title.clone();
    let run = approval.run.clone();
    let what = format!("{} {}", t_what(&approval.what), approval.detail);
    let entry = entry(cx, profile);
    let kept = entry.state.ask(approval);
    if kept && let Some(record) = entry.state.record_mut(&run) {
        record.status = RunStatus::Waiting;
    }
    entry.save();
    if kept {
        notifications::show(
            "Sid",
            &phrase("{} needs your approval", &[&title]),
            what.trim(),
            None,
        );
    }
    kept
}

/// What a waiting action was, in the language of the screens.
fn t_what(english: &str) -> String {
    crate::locale::message(english.to_owned())
}

/// The owner decided, or the run ended: the approval is no longer waiting, and its run goes on.
pub(crate) fn answered(cx: &mut App, profile: u64, approval: &str, run: &str) {
    let entry = entry(cx, profile);
    entry.state.decide(approval);
    if !entry.state.pending.iter().any(|waiting| waiting.run == run)
        && let Some(record) = entry.state.record_mut(run)
        && record.status == RunStatus::Waiting
    {
        record.status = RunStatus::Running;
    }
    entry.save();
}

/// A run ended: its record, what it found, and a notification.
#[allow(clippy::too_many_arguments)]
pub(crate) fn finished(
    cx: &mut App,
    profile: u64,
    run: &str,
    status: RunStatus,
    summary: &str,
    steps: &[String],
    links: &[String],
    folder: &str,
) {
    let now = now();
    // What the run found is kept in its own folder too, where the Runs page shows it.
    if !folder.is_empty() {
        let note = serde_json::json!({
            "status": status.key(),
            "summary": summary,
            "steps": steps,
            "links": links,
        });
        let path = cx
            .global::<crate::agent_settings::AgentHub>()
            .runs_folder()
            .join(folder)
            .join("schedule.json");
        if let Err(error) = std::fs::write(&path, note.to_string()) {
            eprintln!("Sid: could not keep what the scheduled task found: {error}");
        }
    }
    let entry = entry(cx, profile);
    let mut title = String::new();
    entry.state.pending.retain(|waiting| waiting.run != run);
    if let Some(record) = entry.state.record_mut(run) {
        for step in steps {
            record.step(step);
        }
        for link in links {
            record.link(link);
        }
        record.folder = folder.to_owned();
        record.finish(status, summary, now);
        title.clone_from(&record.title);
    }
    entry.save();
    let (heading, body) = match status {
        RunStatus::Completed => (phrase("{} finished", &[&title]), clip(summary.trim(), 140)),
        RunStatus::Stopped => (phrase("{} stopped", &[&title]), clip(summary.trim(), 140)),
        _ => (
            phrase("{} did not finish", &[&title]),
            clip(summary.trim(), 140),
        ),
    };
    notifications::show("Sid", &heading, &body, None);
}

/// A task that could not even start is kept as a run that failed, and the owner is told.
fn failed_to_start(cx: &mut App, profile: u64, task: &Schedule, occurrence: Moment, why: &str) {
    let now = now();
    let entry = entry(cx, profile);
    let mut record = RunRecord::started(&task.id, &task.title(), occurrence, now);
    record.finish(RunStatus::Failed, why, now);
    entry.state.push(record);
    entry.state.fired.insert(task.id.clone(), occurrence);
    entry.save();
    notifications::show(
        "Sid",
        &phrase("{} did not start", &[&task.title()]),
        &clip(why, 140),
        None,
    );
}

/// Looks at every profile with a window open: what came up gets started or reported.
fn tick(cx: &mut App) {
    let profiles: Vec<u64> = cx
        .global::<Profiles>()
        .windows
        .iter()
        .filter(|(_, windows)| !windows.is_empty())
        .map(|(id, _)| *id)
        .collect();
    let now = now();
    for id in profiles {
        let schedules = profile_store(id, cx).profile().preferences.agent.schedules;
        let wanted: Vec<String> = cx
            .global::<Schedules>()
            .run_now
            .iter()
            .filter(|(profile, _)| *profile == id)
            .map(|(_, schedule)| schedule.clone())
            .collect();
        if schedules.is_empty()
            && wanted.is_empty()
            && !cx.global::<Schedules>().entries.contains_key(&id)
        {
            continue;
        }
        let entry = entry(cx, id);
        let known: Vec<String> = schedules.iter().map(|task| task.id.clone()).collect();
        entry.state.keep_only(&known);
        let came_up = schedules_due(&schedules, &entry.state.fired, now);
        let mut changed = false;
        let mut to_run = Vec::new();
        for due in came_up {
            let Some(task) = schedules.iter().find(|task| task.id == due.id) else {
                continue;
            };
            // A reminder is told, late or not, and waits for the person; it never runs.
            if task.is_reminder() {
                if let Some(at) = due.run.or(due.last_missed) {
                    entry.state.fired.insert(task.id.clone(), at);
                    if entry.state.remind(&task.id, at) {
                        tell_reminder(task);
                    }
                    changed = true;
                }
                continue;
            }
            if due.missed > 0
                && let Some(latest) = due.last_missed
            {
                entry.state.push(RunRecord::missed(
                    &task.id,
                    &task.title(),
                    latest,
                    due.missed,
                    now,
                ));
                entry.state.fired.insert(task.id.clone(), latest);
                changed = true;
                notifications::show(
                    "Sid",
                    &phrase("{} was missed", &[&task.title()]),
                    t("Sid was not able to start it at its time, so it was not run."),
                    None,
                );
            }
            if let Some(occurrence) = due.run {
                to_run.push((task.clone(), occurrence));
            }
        }
        // A reminder put off is told again at the time it was put off to.
        for woken in entry.state.wake(now) {
            if let Some(task) = schedules.iter().find(|task| task.id == woken.schedule) {
                tell_reminder(task);
            }
            changed = true;
        }
        if changed {
            entry.save();
        }
        // Tasks asked for in Settings run now, as their own occurrence; a reminder never runs.
        let mut asked = Vec::new();
        for schedule in wanted {
            if let Some(task) = schedules
                .iter()
                .find(|task| task.id == schedule && !task.is_reminder())
            {
                asked.push((task.clone(), now));
            }
        }
        for (task, occurrence) in to_run {
            start_in_a_window(cx, id, &task, occurrence, now, true);
        }
        let mut served = Vec::new();
        for (task, occurrence) in asked {
            if start_in_a_window(cx, id, &task, occurrence, now, false) {
                served.push(task.id);
            }
        }
        // A request that nothing can serve (the task was deleted, or one of it is running) is
        // dropped; one that waits for a free window stays.
        let schedules_now = cx.global_mut::<Schedules>();
        schedules_now.run_now.retain(|(profile, schedule)| {
            *profile != id
                || (!served.contains(schedule) && schedules.iter().any(|task| &task.id == schedule))
        });
    }
}

/// Starts a task in a window of the profile that can take it. True when the occurrence is
/// handled (a run started, or it failed to start for good), false when it waits for a window.
fn start_in_a_window(
    cx: &mut App,
    profile: u64,
    task: &Schedule,
    occurrence: Moment,
    now: Moment,
    scheduled: bool,
) -> bool {
    if entry(cx, profile).state.is_running(&task.id) {
        // One run of a task at a time. An occurrence that comes while it runs waits, and is
        // missed when it has waited too long; a request made in Settings is dropped.
        return !scheduled;
    }
    let handles = cx
        .global::<Profiles>()
        .windows
        .get(&profile)
        .cloned()
        .unwrap_or_default();
    for handle in handles.into_iter().rev() {
        if !handle
            .read(cx)
            .is_ok_and(|browser| browser.can_host_scheduled())
        {
            continue;
        }
        let task = task.clone();
        let started = handle.update(cx, |browser, window, cx| {
            browser.start_scheduled(&task, occurrence, now, window, cx)
        });
        match started {
            Ok(Ok(record)) => {
                let entry = entry(cx, profile);
                if scheduled {
                    entry
                        .state
                        .fired
                        .insert(record.schedule.clone(), occurrence);
                }
                entry.state.push(record);
                entry.save();
                return true;
            }
            Ok(Err(StartError::Busy)) | Err(_) => continue,
            Ok(Err(StartError::Failed(why))) => {
                failed_to_start(cx, profile, &task, occurrence, &why);
                return true;
            }
        }
    }
    false
}
