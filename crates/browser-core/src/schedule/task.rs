//! A scheduled task: a prompt the agent runs by itself, or a reminder for the person, with when it comes up
//! (`Repeat`). Moved from `repeat.rs` as it was; reminders are the app's docs/full-agent-harness.md §4.6 (the owner's
//! decision of 2026-12-15, §10.1).

use serde::{Deserialize, Serialize};

use super::{moment::Moment, repeat::Repeat};

/// What a scheduled item is: a task the agent runs, or a reminder that is told to the person and never runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScheduleKind {
    #[default]
    Task,
    Reminder,
}

/// A prompt the agent runs by itself at a time, on the sites it names; or, of kind `Reminder`, words told to the
/// person at their time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule {
    /// Names the task in the run state; never shown.
    pub id: String,
    /// What the task is called in Settings and in the notifications.
    #[serde(default)]
    pub name: String,
    /// What the agent is asked to do.
    #[serde(default)]
    pub prompt: String,
    pub repeat: Repeat,
    #[serde(default)]
    pub paused: bool,
    /// Occurrences before this moment are not this task's. Set on every save, so a task saved at
    /// noon with a time of eight does not run the morning that has gone.
    #[serde(default)]
    pub since: Moment,
    /// The sites the run may open: host names, with their subdomains. The run starts on the first. A reminder has none.
    #[serde(default)]
    pub sites: Vec<String>,
    /// A task, or a reminder. Tasks saved before reminders were read as tasks.
    #[serde(default)]
    pub kind: ScheduleKind,
}

impl Schedule {
    /// A task that can be saved: it has a prompt, a time that exists and a site to work on. A reminder needs no site.
    pub fn is_complete(&self) -> bool {
        !self.id.is_empty()
            && !self.prompt.trim().is_empty()
            && self.repeat.is_valid()
            && (self.is_reminder() || !self.sites.is_empty())
    }

    /// Whether it is told to the person at its time, and never run.
    pub fn is_reminder(&self) -> bool {
        self.kind == ScheduleKind::Reminder
    }

    /// The name shown for the task: its own, else the start of its prompt.
    pub fn title(&self) -> String {
        let name = self.name.trim();
        if !name.is_empty() {
            return name.chars().take(80).collect();
        }
        self.prompt.trim().chars().take(60).collect()
    }

    /// The next time the task comes up, counted from `now`; none for one that is paused, done or
    /// not complete.
    pub fn next(&self, now: Moment, fired: Option<Moment>) -> Option<Moment> {
        if self.paused || !self.is_complete() {
            return None;
        }
        let floor = [Some(self.since), fired].into_iter().flatten().max()?;
        self.repeat.next_after(floor.max(now))
    }

    /// Whether a one-time task has come and gone.
    pub fn is_finished(&self, fired: Option<Moment>) -> bool {
        match self.repeat {
            Repeat::Once { at } => fired.is_some_and(|fired| fired >= at),
            _ => false,
        }
    }
}
