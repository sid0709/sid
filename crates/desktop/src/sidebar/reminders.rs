//! The window's answers to a run's reminder tools (`sid_harness::conduct::toolbox`, docs/full-agent-harness.md
//! §4.6): the profile's reminders, and one added as Settings adds it, after the person allowed it.

use browser_core::{
    MAX_SCHEDULES, Moment, Schedule, ScheduleForm, ScheduleKind, ScheduleState, Weekday,
    build_schedule,
};
use engine_cef::PageReply;
use gpui::Context;
use serde_json::{Value, json};
use sid_harness::conduct::toolbox::ReminderAsk;

use super::today::repeat_words;
use crate::{app::schedules, window::BrowserWindow};

impl BrowserWindow {
    /// The profile's reminders: what each says, how often and when next it comes, and whether it came and waits.
    pub(super) fn reminders_told(&self, cx: &mut Context<Self>) -> Value {
        let tasks = &self.profile.preferences.agent.schedules;
        let state = self
            .profile_id
            .filter(|_| !self.kind.is_private() && tasks.iter().any(Schedule::is_reminder))
            .map(|profile| schedules::state(cx, profile))
            .unwrap_or_default();
        told(tasks, &state, schedules::now())
    }

    /// Adds the reminder a run asked for, which the person allowed: checked and made as Settings makes one.
    pub(super) fn add_reminder(&mut self, ask: &ReminderAsk) -> PageReply {
        if self.kind.is_private() {
            return Err("A private window keeps no reminders.".into());
        }
        let list = &self.profile.preferences.agent.schedules;
        if list.len() >= MAX_SCHEDULES {
            return Err(
                "The person keeps as many scheduled tasks and reminders as Sid holds: one must be \
                 deleted in Settings first."
                    .into(),
            );
        }
        let taken: Vec<String> = list.iter().map(|task| task.id.clone()).collect();
        let now = schedules::now();
        let reminder = made(ask, now, &taken).ok_or(
            "That reminder cannot be kept: its time must exist and still be to come (a date for \
             once, the days for weekly).",
        )?;
        let answer = json!({
            "added": true,
            "text": reminder.title(),
            "how_often": repeat_words(&reminder.repeat),
            "next": reminder.next(now, None).map(|next| next.to_string()),
        });
        self.profile.preferences.agent.schedules.push(reminder);
        self.save_profile();
        Ok(answer)
    }
}

/// The reminder `ask` describes, made at `now`; none when it does not make one (a time gone, a day that is none).
fn made(ask: &ReminderAsk, now: Moment, taken: &[String]) -> Option<Schedule> {
    let days = ask
        .days
        .iter()
        .filter_map(|key| Weekday::from_key(key))
        .fold(0u8, |bits, day| bits | 1 << day.index());
    build_schedule(
        &ScheduleForm {
            prompt: &ask.text,
            repeat: &ask.repeat,
            time: &ask.time,
            date: &ask.date,
            days,
            kind: ScheduleKind::Reminder,
            ..ScheduleForm::default()
        },
        now,
        taken,
    )
}

/// What the run is told of the reminders.
fn told(tasks: &[Schedule], state: &ScheduleState, now: Moment) -> Value {
    let reminders: Vec<Value> = tasks
        .iter()
        .filter(|task| task.is_reminder())
        .map(|task| {
            let waiting = state
                .reminded
                .iter()
                .find(|reminded| reminded.schedule == task.id);
            json!({
                "text": task.title(),
                "how_often": repeat_words(&task.repeat),
                "next": task
                    .next(now, state.fired.get(&task.id).copied())
                    .map(|next| next.to_string()),
                "paused": task.paused,
                "came": waiting
                    .filter(|reminded| reminded.snoozed.is_none())
                    .map(|reminded| reminded.at.to_string()),
                "snoozed_until": waiting
                    .and_then(|reminded| reminded.snoozed)
                    .map(|until| until.to_string()),
            })
        })
        .collect();
    json!({ "count": reminders.len(), "reminders": reminders })
}

#[cfg(test)]
mod tests {
    use browser_core::{Reminded, Repeat};

    use super::*;

    fn at(day: u8, hour: u8, minute: u8) -> Moment {
        Moment::new(2026, 12, day, hour, minute).unwrap()
    }

    fn ask(repeat: &str, date: &str, days: &[&str]) -> ReminderAsk {
        ReminderAsk {
            text: "Renew the passport".into(),
            repeat: repeat.into(),
            time: "15:00".into(),
            date: date.into(),
            days: days.iter().map(|day| (*day).to_owned()).collect(),
        }
    }

    #[test]
    fn a_reminder_a_run_asks_for_is_made_as_settings_makes_one_and_a_time_gone_is_refused() {
        let now = at(15, 10, 0);
        let once = made(&ask("once", "2026-12-18", &[]), now, &[]).expect("Friday at three");
        assert!(once.is_reminder() && once.sites.is_empty());
        assert_eq!(once.repeat, Repeat::Once { at: at(18, 15, 0) });
        let weekly = made(&ask("weekly", "", &["mon", "thu"]), now, &[]).expect("weekly");
        assert_eq!(weekly.repeat.days(), 0b000_1001);
        assert!(
            made(&ask("once", "2026-12-14", &[]), now, &[]).is_none(),
            "yesterday is gone"
        );
        assert!(
            made(&ask("once", "2026-02-30", &[]), now, &[]).is_none(),
            "no such day"
        );
    }

    #[test]
    fn the_run_is_told_each_reminder_with_when_it_comes_and_whether_it_came() {
        let mut reminder = made(&ask("daily", "", &[]), at(1, 0, 0), &[]).unwrap();
        reminder.id = "r".into();
        let state = ScheduleState {
            fired: [("r".to_owned(), at(15, 15, 0))].into_iter().collect(),
            reminded: vec![Reminded {
                schedule: "r".into(),
                at: at(15, 15, 0),
                snoozed: None,
            }],
            ..ScheduleState::default()
        };
        let told = told(&[reminder], &state, at(15, 16, 0));
        assert_eq!(told["count"], 1);
        let first = &told["reminders"][0];
        assert_eq!(first["text"], "Renew the passport");
        assert_eq!(first["how_often"], "Every day at 3:00 PM");
        assert_eq!(first["next"], "2026-12-16 15:00");
        assert_eq!(first["came"], "2026-12-15 15:00");
        assert!(first["snoozed_until"].is_null());
    }
}
