//! The Full Agent's Today rail (docs/full-agent-harness.md §3.2, §11.3 W5). The harness merges this window's
//! missions with what the app says comes up (`sid_harness::mission::agenda`); here the profile's scheduled tasks and
//! what their runs do are handed in as plain items, and what the person does with a line is done as the panel and
//! Settings do it.

use std::time::{SystemTime, UNIX_EPOCH};

use agent_home::{SettingsPage, TodayAction};
use browser_core::{Moment, Repeat, RunStatus, Schedule, ScheduleState, Weekday};
use gpui::{Context, Window};
use sid_harness::mission::{
    Intent,
    agenda::{self, Approval, Feed, LastHow, Reminder, Source, Task, TaskRun},
};

use crate::{app::schedules, window::BrowserWindow};

mod calendar;

impl BrowserWindow {
    /// Hands the Full Agent the day again when it asks for it, while it is shown.
    pub(crate) fn poll_today(&mut self, cx: &mut Context<Self>) {
        let due = self.full_agent
            && self
                .agent
                .as_ref()
                .is_some_and(|home| home.read(cx).today_due());
        if due {
            self.show_today(cx);
        }
    }

    /// The day as it is now: this window's missions and the profile's scheduled tasks, in the harness's order.
    fn show_today(&mut self, cx: &mut Context<Self>) {
        let Some(home) = self.agent.clone() else {
            return;
        };
        let mut feed = self.today_feed(cx);
        let calendar = match self.profile_id.filter(|_| !self.kind.is_private()) {
            Some(profile) => {
                let (events, connected) = self.calendar(profile, cx);
                feed.events = events;
                connected
            }
            None => false,
        };
        let missions = &self.sidebar.missions;
        let items = agenda::today(
            missions
                .ids()
                .filter_map(|id| missions.snapshot(id).map(|mission| (id, mission))),
            &feed,
            now_ms(),
        );
        home.update(cx, |home, cx| home.show_today(items, calendar, cx));
    }

    /// The profile's scheduled tasks, what their runs do and wait for. A private window runs none.
    fn today_feed(&self, cx: &mut Context<Self>) -> Feed {
        let tasks = &self.profile.preferences.agent.schedules;
        let profile = self.profile_id.filter(|_| !self.kind.is_private());
        let Some(profile) = profile.filter(|_| !tasks.is_empty()) else {
            return Feed::default();
        };
        let state = schedules::state(cx, profile);
        let offset = i64::from(crate::window::local_now().offset().whole_seconds());
        feed(tasks, &state, schedules::now(), offset)
    }

    /// Does what the person asked of a line of the rail.
    pub(crate) fn today_request(
        &mut self,
        source: &Source,
        action: TodayAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let profile = self.profile_id.filter(|_| !self.kind.is_private());
        match (source, action) {
            (Source::Mission { id }, TodayAction::Open) => self.open_mission(id, window, cx),
            (Source::Mission { id }, TodayAction::Stop | TodayAction::GiveBack) => {
                let intent = if action == TodayAction::Stop {
                    Intent::Stop
                } else {
                    Intent::GiveBack
                };
                if let Some(serial) = self.sidebar.serial_of(id) {
                    // The one rule of both views: the mission's chat comes in for it.
                    self.with_chat(serial, |browser| {
                        browser.act_on_mission(intent, cx);
                    });
                }
            }
            (Source::TaskRun { run, .. }, TodayAction::Stop) => {
                if let Some(profile) = profile {
                    schedules::stop(cx, profile, run);
                }
            }
            (Source::Task { id }, TodayAction::RunNow) => {
                if let Some(profile) = profile {
                    schedules::request_run(cx, profile, id);
                }
            }
            (Source::Task { id }, TodayAction::Pause | TodayAction::Resume) => {
                self.pause_task(id, action == TodayAction::Pause);
            }
            (Source::Approval { id, .. }, TodayAction::Allow | TodayAction::Skip) => {
                if let Some(profile) = profile {
                    schedules::decide(cx, profile, id, action == TodayAction::Allow);
                }
            }
            (Source::Reminder { id }, TodayAction::Done) => {
                if let Some(profile) = profile {
                    schedules::reminder_done(cx, profile, id);
                }
            }
            (Source::Reminder { id }, TodayAction::Snooze { tomorrow }) => {
                if let Some(profile) = profile {
                    schedules::snooze(cx, profile, id, tomorrow);
                }
            }
            _ => {}
        }
        self.show_today(cx);
    }

    /// Opens Settings where tasks are scheduled or a calendar is connected: its tab when one is open, else a new one.
    pub(crate) fn open_settings_page(
        &mut self,
        page: SettingsPage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let address = match page {
            SettingsPage::Tasks => "sid://settings/agent",
            SettingsPage::Apps => "sid://settings/apps",
        };
        self.show_browser(window, cx);
        self.open_builtin(address, window, cx);
    }

    /// The mission's card when the Full Agent shows it; else its chat in the panel, on the tab its run works in.
    fn open_mission(&mut self, mission: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(serial) = self.sidebar.serial_of(mission) else {
            return;
        };
        if self.full_mission == Some(serial) {
            if let Some(home) = &self.agent {
                home.update(cx, |home, cx| home.show_live_mission(cx));
            }
            return;
        }
        let tab = self
            .with_chat(serial, |browser| {
                let sidebar = &browser.sidebar;
                sidebar
                    .run
                    .as_ref()
                    .map(|run| run.tab)
                    .or_else(|| sidebar.belongs.last().copied())
            })
            .flatten();
        self.show_browser(window, cx);
        if let Some(tab) = tab {
            self.activate(tab, window, cx);
        }
        if !self.sidebar.open {
            self.toggle_agent(window, cx);
        }
    }

    /// Pauses a scheduled task or wakes it, as Settings does: what came up while it was paused is not run.
    fn pause_task(&mut self, id: &str, pause: bool) {
        let Some(task) = self
            .profile
            .preferences
            .agent
            .schedules
            .iter_mut()
            .find(|task| task.id == id)
        else {
            return;
        };
        task.paused = pause;
        if !pause {
            task.since = schedules::now();
        }
        self.save_profile();
    }
}

/// The scheduled tasks that can run, with their next run, the run that goes on and how the last ended, and the
/// actions their runs wait on; and the reminders, with the one that came or was put off. `offset` is the clock's, in
/// seconds ahead of UTC.
fn feed(tasks: &[Schedule], state: &ScheduleState, now: Moment, offset: i64) -> Feed {
    let ms = |moment: Moment| moment_ms(moment, offset);
    let reminders = tasks
        .iter()
        .filter(|task| task.is_reminder() && task.is_complete())
        .map(|task| {
            let waiting = state
                .reminded
                .iter()
                .find(|reminded| reminded.schedule == task.id);
            Reminder {
                id: task.id.clone(),
                text: task.title(),
                when: repeat_words(&task.repeat),
                next_ms: task.next(now, state.fired.get(&task.id).copied()).map(ms),
                due_ms: waiting
                    .filter(|reminded| reminded.snoozed.is_none())
                    .map(|reminded| ms(reminded.at)),
                snoozed_ms: waiting.and_then(|reminded| reminded.snoozed).map(ms),
                paused: task.paused,
            }
        })
        .collect();
    let tasks = tasks
        .iter()
        .filter(|task| task.is_complete() && !task.is_reminder())
        .map(|task| {
            let records: Vec<_> = state
                .history
                .iter()
                .filter(|record| record.schedule == task.id)
                .collect();
            let running = records
                .iter()
                .rev()
                .find(|record| !record.status.is_over())
                .map(|record| TaskRun {
                    run: record.id.clone(),
                    since_ms: record.started.map_or_else(now_ms, ms),
                    step: record.steps.last().cloned().unwrap_or_default(),
                });
            let last = records
                .iter()
                .rev()
                .find(|record| record.status.is_over())
                .map(|record| last_how(record.status));
            Task {
                id: task.id.clone(),
                title: task.title(),
                when: repeat_words(&task.repeat),
                next_ms: task.next(now, state.fired.get(&task.id).copied()).map(ms),
                paused: task.paused,
                running,
                last,
            }
        })
        .collect();
    let approvals = state
        .pending
        .iter()
        .map(|approval| Approval {
            id: approval.id.clone(),
            task: approval.schedule.clone(),
            title: approval.title.clone(),
            what: [approval.what.as_str(), approval.detail.as_str()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
            asked_ms: ms(approval.asked),
        })
        .collect();
    Feed {
        tasks,
        approvals,
        events: Vec::new(),
        reminders,
    }
}

fn last_how(status: RunStatus) -> LastHow {
    match status {
        RunStatus::Failed => LastHow::Failed,
        RunStatus::Stopped => LastHow::Stopped,
        RunStatus::Missed => LastHow::Missed,
        RunStatus::Completed | RunStatus::Running | RunStatus::Waiting => LastHow::Done,
    }
}

/// How often a task runs, in the Full Agent's words: "Weekdays at 8:00 AM".
pub(super) fn repeat_words(repeat: &Repeat) -> String {
    let (hour, minute) = repeat.time();
    let half = if hour >= 12 { "PM" } else { "AM" };
    let time = format!(
        "{}:{minute:02} {half}",
        if hour.is_multiple_of(12) {
            12
        } else {
            hour % 12
        }
    );
    match repeat {
        Repeat::Once { at } => {
            const MONTHS: [&str; 12] = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ];
            let month = MONTHS[usize::from(at.month.clamp(1, 12) - 1)];
            format!("Once on {month} {} at {time}", at.day)
        }
        Repeat::Daily { .. } => format!("Every day at {time}"),
        Repeat::Weekdays { .. } => format!("Weekdays at {time}"),
        Repeat::Weekly { days, .. } => {
            let names: Vec<&str> = Weekday::ALL
                .into_iter()
                .filter(|day| days & (1 << day.index()) != 0)
                .map(|day| {
                    ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][usize::from(day.index())]
                })
                .collect();
            format!("{} at {time}", names.join(", "))
        }
    }
}

/// A minute of the local clock in milliseconds since 1970, on a clock `offset` seconds ahead of UTC.
fn moment_ms(moment: Moment, offset: i64) -> u64 {
    u64::try_from((moment.minutes() * 60 - offset) * 1000).unwrap_or(0)
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

#[cfg(test)]
#[path = "today_tests.rs"]
mod tests;
