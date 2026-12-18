//! The reminders whose time came (docs/full-agent-harness.md §4.6 in the app): each is told to the person once, and
//! waits until they mark it done or snooze it; a snoozed one is told again at the time it was put off to. A reminder is
//! a `Schedule` of kind `Reminder`, which comes up as tasks do (`due`) and never runs.

use serde::{Deserialize, Serialize};

use super::{moment::Moment, state::ScheduleState};

/// The most reminders that wait at once: one more puts the oldest out.
pub const REMINDED_LIMIT: usize = 50;

/// A reminder whose time came.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reminded {
    /// The reminder's task.
    pub schedule: String,
    /// When it came: its occurrence.
    pub at: Moment,
    /// Put off until this moment, when it is told again.
    #[serde(default)]
    pub snoozed: Option<Moment>,
}

impl ScheduleState {
    /// The reminder `schedule` came at `at`: it waits for the person. False when it waits already, for this time or an
    /// earlier one: the person is told once, and an earlier one that still waits stands for both.
    pub fn remind(&mut self, schedule: &str, at: Moment) -> bool {
        if let Some(waiting) = self
            .reminded
            .iter_mut()
            .find(|reminded| reminded.schedule == schedule)
        {
            // A snoozed one that came again is told now, for its newer time.
            if waiting.snoozed.is_some() {
                waiting.at = at;
                waiting.snoozed = None;
                return true;
            }
            return false;
        }
        if self.reminded.len() >= REMINDED_LIMIT {
            self.reminded.remove(0);
        }
        self.reminded.push(Reminded {
            schedule: schedule.to_owned(),
            at,
            snoozed: None,
        });
        true
    }

    /// The person is done with the reminder `schedule`. False when none waited.
    pub fn reminder_done(&mut self, schedule: &str) -> bool {
        let before = self.reminded.len();
        self.reminded
            .retain(|reminded| reminded.schedule != schedule);
        self.reminded.len() != before
    }

    /// Puts the reminder `schedule` off until `until`. False when none waited.
    pub fn snooze(&mut self, schedule: &str, until: Moment) -> bool {
        let Some(waiting) = self
            .reminded
            .iter_mut()
            .find(|reminded| reminded.schedule == schedule)
        else {
            return false;
        };
        waiting.snoozed = Some(until);
        true
    }

    /// The snoozed reminders whose time came again by `now`: they wait for the person again, and are told once more.
    pub fn wake(&mut self, now: Moment) -> Vec<Reminded> {
        let mut woken = Vec::new();
        for reminded in &mut self.reminded {
            if reminded.snoozed.is_some_and(|until| until <= now) {
                reminded.snoozed = None;
                woken.push(reminded.clone());
            }
        }
        woken
    }

    /// The reminders that wait for the person now: told, and not put off.
    pub fn waiting_reminders(&self) -> impl Iterator<Item = &Reminded> {
        self.reminded
            .iter()
            .filter(|reminded| reminded.snoozed.is_none())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(day: u8, hour: u8, minute: u8) -> Moment {
        Moment::new(2026, 12, day, hour, minute).unwrap()
    }

    #[test]
    fn a_reminder_is_told_once_waits_until_done_and_a_snoozed_one_comes_again() {
        let mut state = ScheduleState::default();
        assert!(state.remind("r1", at(15, 9, 0)));
        assert!(
            !state.remind("r1", at(16, 9, 0)),
            "told once while it waits"
        );
        assert_eq!(state.waiting_reminders().count(), 1);
        assert!(state.snooze("r1", at(15, 10, 0)));
        assert_eq!(state.waiting_reminders().count(), 0, "put off");
        assert!(state.wake(at(15, 9, 30)).is_empty());
        let woken = state.wake(at(15, 10, 0));
        assert_eq!(woken.len(), 1);
        assert_eq!(woken[0].at, at(15, 9, 0));
        assert_eq!(state.waiting_reminders().count(), 1);
        assert!(state.reminder_done("r1"));
        assert!(!state.reminder_done("r1"));
        assert!(!state.snooze("r1", at(15, 11, 0)));
    }

    #[test]
    fn a_snoozed_reminder_whose_next_time_comes_is_told_for_it_and_a_state_from_before_reads_with_none()
     {
        let mut state = ScheduleState::default();
        state.remind("daily", at(15, 9, 0));
        state.snooze("daily", at(16, 12, 0));
        assert!(
            state.remind("daily", at(16, 9, 0)),
            "its next time came while it was put off"
        );
        assert_eq!(
            state
                .waiting_reminders()
                .map(|reminded| reminded.at)
                .collect::<Vec<_>>(),
            [at(16, 9, 0)]
        );
        let older: ScheduleState =
            serde_json::from_str(r#"{"fired":{},"history":[],"pending":[]}"#).unwrap();
        assert!(older.reminded.is_empty());
        state.keep_only(&[]);
        assert!(
            state.reminded.is_empty(),
            "a deleted reminder's wait goes with it"
        );
    }
}
