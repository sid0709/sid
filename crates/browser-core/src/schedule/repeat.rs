//! A scheduled task and when it comes up: once, every day, on weekdays, or on chosen days of the
//! week, at a time of day in local time. Everything here is given the current moment by its caller
//! (the system clock is never read), so the maths is tested with any clock.
//!
//! What a run does when it comes up is decided elsewhere (`due` only says which occurrences are
//! to run and which went by unhandled).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::moment::{Moment, Weekday};

/// How late an occurrence may start and still run: later than this, it is reported as missed and
/// never run afterwards.
pub const GRACE_MINUTES: i64 = 10;

/// The most occurrences `due` walks through for one schedule in one call; a computer that was off
/// for years reports "at least this many missed" and goes on.
const MAX_WALK: u32 = 2_000;

/// The most scheduled tasks a profile keeps.
pub const MAX_SCHEDULES: usize = 50;

/// When a task comes up, in local time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Repeat {
    /// One time, at this moment.
    Once { at: Moment },
    /// Every day at this time.
    Daily { hour: u8, minute: u8 },
    /// Monday to Friday at this time.
    Weekdays { hour: u8, minute: u8 },
    /// On the days of `days` (a bit for each, Monday the lowest) at this time.
    Weekly { days: u8, hour: u8, minute: u8 },
}

impl Default for Repeat {
    fn default() -> Self {
        Self::Daily { hour: 9, minute: 0 }
    }
}

impl Repeat {
    /// The days of the week as the bits of `Weekly::days` have them.
    pub const WEEKDAYS: u8 = 0b001_1111;
    pub const EVERY_DAY: u8 = 0b111_1111;

    /// Whether the time of day and the days make sense.
    pub fn is_valid(&self) -> bool {
        match *self {
            Self::Once { .. } => true,
            Self::Daily { hour, minute } | Self::Weekdays { hour, minute } => {
                hour < 24 && minute < 60
            }
            Self::Weekly { days, hour, minute } => {
                hour < 24 && minute < 60 && days != 0 && days <= Self::EVERY_DAY
            }
        }
    }

    /// The hour and minute it comes up at.
    pub fn time(&self) -> (u8, u8) {
        match *self {
            Self::Once { at } => (at.hour, at.minute),
            Self::Daily { hour, minute }
            | Self::Weekdays { hour, minute }
            | Self::Weekly { hour, minute, .. } => (hour, minute),
        }
    }

    /// The days of the week it comes up on, as the bits of `Weekly::days`.
    pub fn days(&self) -> u8 {
        match *self {
            Self::Once { at } => 1 << at.weekday().index(),
            Self::Daily { .. } => Self::EVERY_DAY,
            Self::Weekdays { .. } => Self::WEEKDAYS,
            Self::Weekly { days, .. } => days,
        }
    }

    /// Whether it comes up on this day of the week (a one-time task, on its own day).
    pub fn includes(&self, day: Weekday) -> bool {
        self.days() & (1 << day.index()) != 0
    }

    /// The first occurrence later than `after`, when there is one.
    pub fn next_after(&self, after: Moment) -> Option<Moment> {
        if !self.is_valid() {
            return None;
        }
        if let Self::Once { at } = *self {
            return (at > after).then_some(at);
        }
        let (hour, minute) = self.time();
        let mut candidate = after.at(hour, minute)?;
        if candidate <= after {
            candidate = candidate.add_days(1)?;
        }
        // A week holds every day of the week once: the search ends within it.
        for _ in 0..8 {
            if self.includes(candidate.weekday()) {
                return Some(candidate);
            }
            candidate = candidate.add_days(1)?;
        }
        None
    }
}

/// A prompt the agent runs by itself at a time, on the sites it names.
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
    /// The sites the run may open: host names, with their subdomains. The run starts on the first.
    #[serde(default)]
    pub sites: Vec<String>,
}

impl Schedule {
    /// A task that can be saved: it has a prompt, a time that exists and a site to work on.
    pub fn is_complete(&self) -> bool {
        !self.id.is_empty()
            && !self.prompt.trim().is_empty()
            && self.repeat.is_valid()
            && !self.sites.is_empty()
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

/// What came up for a task since it was last looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    pub id: String,
    /// Occurrences that went by with no run: how many (at least) and the latest of them. They are
    /// reported once; the run state moves past them (`last_missed`).
    pub missed: u32,
    pub last_missed: Option<Moment>,
    /// The occurrence to run now: the latest one, when it is at most `GRACE_MINUTES` late.
    pub run: Option<Moment>,
}

/// What came up for each task by `now`. `fired` is the latest occurrence each task has handled (run
/// or reported as missed); a task that was saved after an occurrence does not have it come up.
/// Paused and incomplete tasks have nothing come up, and what went by while they were paused is
/// not reported later: pausing moves the task past it (`Schedule::since` is set when it is saved
/// again).
pub fn due(schedules: &[Schedule], fired: &BTreeMap<String, Moment>, now: Moment) -> Vec<Due> {
    let mut found = Vec::new();
    for schedule in schedules {
        if schedule.paused || !schedule.is_complete() {
            continue;
        }
        let floor = [Some(schedule.since), fired.get(&schedule.id).copied()]
            .into_iter()
            .flatten()
            .max();
        let Some(floor) = floor else { continue };
        let mut cursor = floor;
        let mut walked = 0;
        let mut last = None;
        let mut before_last = None;
        while walked < MAX_WALK {
            let Some(next) = schedule
                .repeat
                .next_after(cursor)
                .filter(|next| *next <= now)
            else {
                break;
            };
            before_last = last;
            last = Some(next);
            cursor = next;
            walked += 1;
        }
        let Some(last) = last else { continue };
        let recent = now.minutes_since(last) <= GRACE_MINUTES;
        let (missed, last_missed) = if recent {
            (walked - 1, before_last)
        } else {
            (walked, Some(last))
        };
        found.push(Due {
            id: schedule.id.clone(),
            missed,
            last_missed,
            run: recent.then_some(last),
        });
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(year: i32, month: u8, day: u8, hour: u8, minute: u8) -> Moment {
        Moment::new(year, month, day, hour, minute).unwrap()
    }

    fn daily(id: &str, hour: u8, minute: u8, since: Moment) -> Schedule {
        Schedule {
            id: id.into(),
            name: String::new(),
            prompt: "Check the weather".into(),
            repeat: Repeat::Daily { hour, minute },
            paused: false,
            since,
            sites: vec!["weather.example".into()],
        }
    }

    #[test]
    fn a_daily_task_comes_up_at_its_time_each_day() {
        let repeat = Repeat::Daily {
            hour: 8,
            minute: 30,
        };
        // 2026-12-06 is a Sunday.
        assert_eq!(
            repeat.next_after(at(2026, 12, 6, 8, 0)),
            Some(at(2026, 12, 6, 8, 30))
        );
        // The minute itself has come: the next is tomorrow's.
        assert_eq!(
            repeat.next_after(at(2026, 12, 6, 8, 30)),
            Some(at(2026, 12, 7, 8, 30))
        );
        assert_eq!(
            repeat.next_after(at(2026, 12, 31, 23, 59)),
            Some(at(2027, 1, 1, 8, 30))
        );
    }

    #[test]
    fn weekday_tasks_skip_the_weekend() {
        let repeat = Repeat::Weekdays { hour: 9, minute: 0 };
        // Friday evening goes to Monday.
        assert_eq!(
            repeat.next_after(at(2026, 12, 4, 18, 0)),
            Some(at(2026, 12, 7, 9, 0))
        );
        // Sunday morning too.
        assert_eq!(
            repeat.next_after(at(2026, 12, 6, 8, 0)),
            Some(at(2026, 12, 7, 9, 0))
        );
        assert_eq!(
            repeat.next_after(at(2026, 12, 7, 8, 59)),
            Some(at(2026, 12, 7, 9, 0))
        );
    }

    #[test]
    fn a_weekly_task_comes_up_on_the_days_chosen() {
        // Tuesday and Saturday.
        let days = (1 << Weekday::Tuesday.index()) | (1 << Weekday::Saturday.index());
        let repeat = Repeat::Weekly {
            days,
            hour: 7,
            minute: 15,
        };
        // Sunday 2026-12-06: the next Tuesday is the 8th.
        assert_eq!(
            repeat.next_after(at(2026, 12, 6, 12, 0)),
            Some(at(2026, 12, 8, 7, 15))
        );
        assert_eq!(
            repeat.next_after(at(2026, 12, 8, 7, 15)),
            Some(at(2026, 12, 12, 7, 15))
        );
        // A week with no day is not a schedule.
        let none = Repeat::Weekly {
            days: 0,
            hour: 7,
            minute: 15,
        };
        assert!(!none.is_valid());
        assert_eq!(none.next_after(at(2026, 12, 6, 12, 0)), None);
        assert!(
            !Repeat::Daily {
                hour: 24,
                minute: 0
            }
            .is_valid()
        );
    }

    #[test]
    fn a_one_time_task_comes_up_once() {
        let repeat = Repeat::Once {
            at: at(2026, 12, 6, 15, 0),
        };
        assert_eq!(
            repeat.next_after(at(2026, 12, 6, 14, 59)),
            Some(at(2026, 12, 6, 15, 0))
        );
        assert_eq!(repeat.next_after(at(2026, 12, 6, 15, 0)), None);
        let task = Schedule {
            repeat,
            ..daily("a", 0, 0, at(2026, 12, 1, 0, 0))
        };
        assert!(!task.is_finished(None));
        assert!(task.is_finished(Some(at(2026, 12, 6, 15, 0))));
    }

    #[test]
    fn an_occurrence_in_an_hour_a_clock_change_skipped_is_reported_as_missed() {
        // The model has no zone. A clock that jumps over 02:30 shows 03:05 at its next tick, 35
        // minutes after the occurrence on the wall: past the grace period, so it is missed.
        let task = daily("a", 2, 30, at(2026, 3, 1, 0, 0));
        let fired = BTreeMap::new();
        let found = due(&[task], &fired, at(2026, 3, 29, 3, 5));
        // 02:30 of the 29th came 35 minutes ago: missed, as are the earlier days of March.
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].run, None);
        assert_eq!(found[0].last_missed, Some(at(2026, 3, 29, 2, 30)));
        assert_eq!(found[0].missed, 29);
    }

    #[test]
    fn an_occurrence_that_is_at_most_ten_minutes_late_runs() {
        let task = daily("a", 8, 30, at(2026, 12, 6, 0, 0));
        let fired = BTreeMap::new();
        assert!(due(std::slice::from_ref(&task), &fired, at(2026, 12, 6, 8, 29)).is_empty());
        let found = due(std::slice::from_ref(&task), &fired, at(2026, 12, 6, 8, 30));
        assert_eq!(found[0].run, Some(at(2026, 12, 6, 8, 30)));
        assert_eq!(found[0].missed, 0);
        let found = due(std::slice::from_ref(&task), &fired, at(2026, 12, 6, 8, 40));
        assert_eq!(found[0].run, Some(at(2026, 12, 6, 8, 30)));
        // Eleven minutes late is missed, and never run afterwards.
        let found = due(&[task], &fired, at(2026, 12, 6, 8, 41));
        assert_eq!(found[0].run, None);
        assert_eq!(found[0].missed, 1);
        assert_eq!(found[0].last_missed, Some(at(2026, 12, 6, 8, 30)));
    }

    #[test]
    fn what_was_handled_does_not_come_up_again() {
        let task = daily("a", 8, 30, at(2026, 12, 1, 0, 0));
        let mut fired = BTreeMap::new();
        fired.insert("a".to_owned(), at(2026, 12, 6, 8, 30));
        assert!(due(std::slice::from_ref(&task), &fired, at(2026, 12, 6, 8, 35)).is_empty());
        // Tomorrow's does.
        let found = due(&[task], &fired, at(2026, 12, 7, 8, 31));
        assert_eq!(found[0].run, Some(at(2026, 12, 7, 8, 30)));
    }

    #[test]
    fn days_that_went_by_while_sid_was_closed_are_reported_once_and_the_latest_may_still_run() {
        let task = daily("a", 8, 0, at(2026, 12, 1, 0, 0));
        let mut fired = BTreeMap::new();
        fired.insert("a".to_owned(), at(2026, 12, 2, 8, 0));
        // Opened on the 6th at 08:03: the 3rd, 4th and 5th are missed, the 6th runs.
        let found = due(&[task], &fired, at(2026, 12, 6, 8, 3));
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].missed, 3);
        assert_eq!(found[0].last_missed, Some(at(2026, 12, 5, 8, 0)));
        assert_eq!(found[0].run, Some(at(2026, 12, 6, 8, 0)));
    }

    #[test]
    fn a_task_saved_after_its_time_does_not_run_the_morning_that_went() {
        // Saved at noon with a time of eight: "since" is the save.
        let task = daily("a", 8, 0, at(2026, 12, 6, 12, 0));
        assert!(
            due(
                std::slice::from_ref(&task),
                &BTreeMap::new(),
                at(2026, 12, 6, 12, 1)
            )
            .is_empty()
        );
        let found = due(&[task], &BTreeMap::new(), at(2026, 12, 7, 8, 0));
        assert_eq!(found[0].run, Some(at(2026, 12, 7, 8, 0)));
    }

    #[test]
    fn paused_and_incomplete_tasks_have_nothing_come_up() {
        let now = at(2026, 12, 7, 8, 0);
        let mut paused = daily("a", 8, 0, at(2026, 12, 1, 0, 0));
        paused.paused = true;
        let mut empty_prompt = daily("b", 8, 0, at(2026, 12, 1, 0, 0));
        empty_prompt.prompt = "  ".into();
        let mut no_site = daily("c", 8, 0, at(2026, 12, 1, 0, 0));
        no_site.sites.clear();
        assert!(
            due(
                &[paused.clone(), empty_prompt, no_site],
                &BTreeMap::new(),
                now
            )
            .is_empty()
        );
        assert_eq!(paused.next(now, None), None);
    }

    #[test]
    fn a_long_absence_is_counted_up_to_a_limit() {
        let task = daily("a", 8, 0, at(2020, 1, 1, 0, 0));
        let found = due(&[task], &BTreeMap::new(), at(2026, 12, 6, 12, 0));
        assert_eq!(found[0].run, None);
        assert_eq!(found[0].missed, MAX_WALK);
    }

    #[test]
    fn the_next_time_is_shown_from_now_and_after_what_was_handled() {
        let task = daily("a", 8, 0, at(2026, 12, 1, 0, 0));
        let now = at(2026, 12, 6, 9, 0);
        assert_eq!(task.next(now, None), Some(at(2026, 12, 7, 8, 0)));
        let once = Schedule {
            repeat: Repeat::Once {
                at: at(2026, 12, 6, 15, 0),
            },
            ..task
        };
        assert_eq!(once.next(now, None), Some(at(2026, 12, 6, 15, 0)));
        assert_eq!(once.next(now, Some(at(2026, 12, 6, 15, 0))), None);
    }

    #[test]
    fn schedules_are_kept_as_readable_json() {
        let task = daily("a", 8, 30, at(2026, 12, 6, 12, 0));
        let text = serde_json::to_string(&task).unwrap();
        assert!(text.contains(r#""kind":"daily""#), "{text}");
        assert!(text.contains(r#""since":"2026-12-06 12:00""#), "{text}");
        assert_eq!(serde_json::from_str::<Schedule>(&text).unwrap(), task);
        let weekly = Repeat::Weekly {
            days: 0b100_0001,
            hour: 7,
            minute: 5,
        };
        let text = serde_json::to_string(&weekly).unwrap();
        assert_eq!(serde_json::from_str::<Repeat>(&text).unwrap(), weekly);
    }
}
