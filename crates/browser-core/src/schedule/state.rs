//! What scheduled tasks have done, kept in a file of their own in the profile folder, apart from
//! the tasks themselves (which are preferences): the latest occurrence each task has handled, the
//! history of runs with what they found, and the actions waiting for the owner's yes.
//!
//! Sid reads the file as it starts (`settle`): a run that was going on when Sid closed is over,
//! and an approval nobody can give any more is gone.

use std::{collections::BTreeMap, io, path::Path};

use serde::{Deserialize, Serialize};

use super::moment::Moment;

/// Runs kept in the history, newest last.
pub const HISTORY_LIMIT: usize = 100;
/// What one run keeps of what it did.
const STEP_LIMIT: usize = 40;
const LINK_LIMIT: usize = 20;
const LINE_CHARS: usize = 160;
const SUMMARY_CHARS: usize = 2_000;
/// The most approvals that wait at once; a run that asks for more stops.
pub const PENDING_LIMIT: usize = 20;

/// How a run stands or ended.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    /// Working now.
    #[default]
    Running,
    /// Paused until the owner decides on an action.
    Waiting,
    Completed,
    Failed,
    /// The owner stopped it, or Sid closed while it ran.
    Stopped,
    /// Its time came and it could not start within the grace period.
    Missed,
}

impl RunStatus {
    pub fn is_over(self) -> bool {
        !matches!(self, Self::Running | Self::Waiting)
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Stopped => "stopped",
            Self::Missed => "missed",
        }
    }
}

/// One run of a task, or an occurrence that went by.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunRecord {
    /// Names the run: the task and the occurrence.
    pub id: String,
    pub schedule: String,
    /// The task's name when the run was made.
    pub title: String,
    /// The occurrence the run is for.
    pub occurrence: Moment,
    pub started: Option<Moment>,
    pub ended: Option<Moment>,
    pub status: RunStatus,
    /// What the agent answered, or why the run ended.
    #[serde(default)]
    pub summary: String,
    /// What the run did, a line each.
    #[serde(default)]
    pub steps: Vec<String>,
    /// The pages the run visited.
    #[serde(default)]
    pub links: Vec<String>,
    /// How many occurrences this record stands for, when it reports missed ones.
    #[serde(default = "one")]
    pub count: u32,
    /// The run's folder name among the runs, for its steps and screens.
    #[serde(default)]
    pub folder: String,
}

fn one() -> u32 {
    1
}

impl RunRecord {
    /// A run that is starting.
    pub fn started(schedule: &str, title: &str, occurrence: Moment, now: Moment) -> Self {
        Self {
            id: format!("{schedule}@{occurrence}"),
            schedule: schedule.to_owned(),
            title: clip(title, LINE_CHARS),
            occurrence,
            started: Some(now),
            ended: None,
            status: RunStatus::Running,
            summary: String::new(),
            steps: Vec::new(),
            links: Vec::new(),
            count: 1,
            folder: String::new(),
        }
    }

    /// A report that occurrences went by with no run.
    pub fn missed(schedule: &str, title: &str, latest: Moment, count: u32, now: Moment) -> Self {
        Self {
            id: format!("{schedule}@{latest}!"),
            schedule: schedule.to_owned(),
            title: clip(title, LINE_CHARS),
            occurrence: latest,
            started: None,
            ended: Some(now),
            status: RunStatus::Missed,
            summary: String::new(),
            steps: Vec::new(),
            links: Vec::new(),
            count: count.max(1),
            folder: String::new(),
        }
    }

    /// Adds a line of what the run did; the first lines are kept, the rest are left out.
    pub fn step(&mut self, line: &str) {
        let line = clip(line.trim(), LINE_CHARS);
        if !line.is_empty() && self.steps.len() < STEP_LIMIT && self.steps.last() != Some(&line) {
            self.steps.push(line);
        }
    }

    /// Adds a page the run visited, once.
    pub fn link(&mut self, address: &str) {
        let address = clip(address.trim(), 400);
        if !address.is_empty() && self.links.len() < LINK_LIMIT && !self.links.contains(&address) {
            self.links.push(address);
        }
    }

    pub fn finish(&mut self, status: RunStatus, summary: &str, now: Moment) {
        self.status = status;
        self.summary = clip(summary.trim(), SUMMARY_CHARS);
        self.ended = Some(now);
    }
}

/// An action a run wants to take, waiting for the owner.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    /// Names the approval in what the owner presses.
    pub id: String,
    /// The run it belongs to.
    pub run: String,
    pub schedule: String,
    pub title: String,
    /// What it wants to do, in English words (`Ask::words`), and on what.
    pub what: String,
    pub detail: String,
    /// The page it is on.
    pub page: String,
    pub asked: Moment,
}

/// Everything the file keeps.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduleState {
    /// The latest occurrence each task has handled, run or reported.
    pub fired: BTreeMap<String, Moment>,
    pub history: Vec<RunRecord>,
    pub pending: Vec<Approval>,
    /// The reminders whose time came and that wait for the person (`reminders.rs`).
    pub reminded: Vec<super::reminders::Reminded>,
}

impl ScheduleState {
    /// The state in a file; an empty one when there is none or it cannot be read.
    pub fn read(path: &Path) -> Self {
        crate::session::load_json(path)
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    pub fn write(&self, path: &Path) -> io::Result<()> {
        crate::session::save_json(self, path)
    }

    /// What Sid does as it starts: no run is going on, and no yes can be given any more.
    pub fn settle(&mut self, now: Moment) {
        for record in &mut self.history {
            if !record.status.is_over() {
                record.status = RunStatus::Stopped;
                record.ended = Some(now);
                if record.summary.is_empty() {
                    record.summary = "Sid was closed while the task was running.".into();
                }
            }
        }
        self.pending.clear();
    }

    /// Makes room for a new record and keeps it.
    pub fn push(&mut self, record: RunRecord) {
        self.history.push(record);
        let excess = self.history.len().saturating_sub(HISTORY_LIMIT);
        self.history.drain(..excess);
    }

    pub fn record_mut(&mut self, id: &str) -> Option<&mut RunRecord> {
        self.history.iter_mut().rev().find(|record| record.id == id)
    }

    /// Whether a run of the task is going on.
    pub fn is_running(&self, schedule: &str) -> bool {
        self.history
            .iter()
            .any(|record| record.schedule == schedule && !record.status.is_over())
    }

    /// Forgets a task: its place, its history and what waits for it.
    pub fn forget(&mut self, schedule: &str) {
        self.fired.remove(schedule);
        self.history.retain(|record| record.schedule != schedule);
        self.pending
            .retain(|approval| approval.schedule != schedule);
        self.reminded
            .retain(|reminded| reminded.schedule != schedule);
    }

    /// Keeps the files of tasks that exist only.
    pub fn keep_only(&mut self, schedules: &[String]) {
        self.fired.retain(|id, _| schedules.contains(id));
        self.reminded
            .retain(|reminded| schedules.contains(&reminded.schedule));
    }

    /// Adds an approval; false when too many wait.
    pub fn ask(&mut self, approval: Approval) -> bool {
        if self.pending.len() >= PENDING_LIMIT {
            return false;
        }
        self.pending.push(approval);
        true
    }

    /// Takes an approval out, as decided.
    pub fn decide(&mut self, id: &str) -> Option<Approval> {
        let at = self.pending.iter().position(|approval| approval.id == id)?;
        Some(self.pending.remove(at))
    }
}

/// A text cut to `limit` characters, with an ellipsis when it was cut.
pub fn clip(text: &str, limit: usize) -> String {
    let mut chars = text.chars();
    let head: String = chars.by_ref().take(limit).collect();
    if chars.next().is_some() {
        format!("{}…", head.trim_end())
    } else {
        head
    }
}

/// A list read leniently: an entry this version cannot read is left out instead of making the
/// whole file unreadable. A profile that could not be read is replaced by an empty one, so what
/// newer versions add to a list must never take the profile with it.
pub fn lenient<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let values = Vec::<serde_json::Value>::deserialize(deserializer)?;
    Ok(values
        .into_iter()
        .filter_map(|value| serde_json::from_value(value).ok())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day: u8, hour: u8, minute: u8) -> Moment {
        Moment::new(2026, 12, day, hour, minute).unwrap()
    }

    #[test]
    fn a_run_keeps_a_bounded_account_of_itself() {
        let mut record = RunRecord::started("a", "Weather", at(6, 8, 0), at(6, 8, 0));
        for number in 0..100 {
            record.step(&format!("step {number}"));
        }
        record.step("step 99");
        assert_eq!(record.steps.len(), STEP_LIMIT);
        for number in 0..30 {
            record.link(&format!("https://weather.example/{number}"));
        }
        record.link("https://weather.example/1");
        assert_eq!(record.links.len(), LINK_LIMIT);
        let long = "x".repeat(5_000);
        record.finish(RunStatus::Completed, &long, at(6, 8, 3));
        assert_eq!(record.summary.chars().count(), SUMMARY_CHARS + 1);
        assert!(record.summary.ends_with('…'));
        assert!(record.status.is_over());
        assert_eq!(record.ended, Some(at(6, 8, 3)));
    }

    #[test]
    fn a_repeated_line_is_kept_once_in_a_row() {
        let mut record = RunRecord::started("a", "Weather", at(6, 8, 0), at(6, 8, 0));
        record.step("Scrolling");
        record.step("Scrolling");
        record.step("Reading the page");
        record.step("Scrolling");
        assert_eq!(record.steps, ["Scrolling", "Reading the page", "Scrolling"]);
    }

    #[test]
    fn history_is_capped_and_its_newest_kept() {
        let mut state = ScheduleState::default();
        for number in 0..(HISTORY_LIMIT + 5) {
            let mut record = RunRecord::started("a", "t", at(6, 8, 0), at(6, 8, 0));
            record.id = format!("run{number}");
            record.finish(RunStatus::Completed, "ok", at(6, 8, 1));
            state.push(record);
        }
        assert_eq!(state.history.len(), HISTORY_LIMIT);
        assert_eq!(state.history[0].id, "run5");
        assert!(state.record_mut("run104").is_some());
        assert!(state.record_mut("run0").is_none());
    }

    #[test]
    fn sid_starting_ends_the_runs_that_were_going_and_drops_what_waited() {
        let mut state = ScheduleState::default();
        state.push(RunRecord::started("a", "t", at(6, 8, 0), at(6, 8, 0)));
        let mut waiting = RunRecord::started("b", "t", at(6, 9, 0), at(6, 9, 0));
        waiting.status = RunStatus::Waiting;
        state.push(waiting);
        let mut done = RunRecord::started("c", "t", at(5, 9, 0), at(5, 9, 0));
        done.finish(RunStatus::Completed, "fine", at(5, 9, 5));
        state.push(done);
        assert!(state.ask(Approval {
            id: "1".into(),
            run: "b@2026-12-06 09:00".into(),
            schedule: "b".into(),
            title: "t".into(),
            what: "Click a button".into(),
            detail: "Buy".into(),
            page: "https://shop.example/".into(),
            asked: at(6, 9, 1),
        }));
        state.settle(at(7, 7, 0));
        assert!(state.pending.is_empty());
        assert_eq!(state.history[0].status, RunStatus::Stopped);
        assert_eq!(state.history[1].status, RunStatus::Stopped);
        assert!(state.history[0].summary.contains("closed"));
        assert_eq!(state.history[2].status, RunStatus::Completed);
        assert_eq!(state.history[2].summary, "fine");
        assert!(!state.is_running("a"));
    }

    #[test]
    fn the_state_survives_a_round_trip_through_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("schedules.json");
        assert_eq!(ScheduleState::read(&path), ScheduleState::default());
        let mut state = ScheduleState::default();
        state.fired.insert("a".into(), at(6, 8, 0));
        state.push(RunRecord::missed(
            "a",
            "Weather",
            at(5, 8, 0),
            3,
            at(6, 7, 0),
        ));
        state.write(&path).unwrap();
        assert_eq!(ScheduleState::read(&path), state);
        // A file that cannot be read is an empty state, not a failure.
        std::fs::write(&path, b"{ not json").unwrap();
        assert_eq!(ScheduleState::read(&path), ScheduleState::default());
    }

    #[test]
    fn a_task_that_is_deleted_takes_its_history_with_it() {
        let mut state = ScheduleState::default();
        state.fired.insert("a".into(), at(6, 8, 0));
        state.fired.insert("b".into(), at(6, 8, 0));
        state.push(RunRecord::started("a", "t", at(6, 8, 0), at(6, 8, 0)));
        state.push(RunRecord::started("b", "t", at(6, 8, 0), at(6, 8, 0)));
        state.forget("a");
        assert!(!state.fired.contains_key("a"));
        assert_eq!(state.history.len(), 1);
        state.keep_only(&["c".into()]);
        assert!(state.fired.is_empty());
    }

    #[test]
    fn only_so_many_approvals_wait_at_once() {
        let mut state = ScheduleState::default();
        for number in 0..PENDING_LIMIT {
            assert!(state.ask(approval(&number.to_string())));
        }
        assert!(!state.ask(approval("one too many")));
        assert!(state.decide("3").is_some());
        assert!(state.decide("3").is_none());
        assert!(state.ask(approval("fits now")));
    }

    fn approval(id: &str) -> Approval {
        Approval {
            id: id.into(),
            run: "r".into(),
            schedule: "a".into(),
            title: "t".into(),
            what: "Click a button".into(),
            detail: String::new(),
            page: String::new(),
            asked: at(6, 9, 1),
        }
    }

    #[test]
    fn a_list_with_an_entry_from_a_newer_version_loses_only_that_entry() {
        #[derive(Debug, Deserialize)]
        struct Holder {
            #[serde(default, deserialize_with = "lenient")]
            items: Vec<RunStatus>,
        }
        let holder: Holder =
            serde_json::from_str(r#"{"items":["completed","from_the_future","failed"]}"#).unwrap();
        assert_eq!(holder.items, [RunStatus::Completed, RunStatus::Failed]);
        let none: Holder = serde_json::from_str("{}").unwrap();
        assert!(none.items.is_empty());
    }
}
