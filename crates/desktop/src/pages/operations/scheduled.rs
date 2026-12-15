//! What Settings > Agent > Scheduled tasks asks: saving, pausing and deleting a task change the
//! profile's preferences (as every setting does); running one now, and answering what waits for a
//! yes, are for the app (`app::schedules`).

use browser_core::{MAX_SCHEDULES, Moment, ScheduleForm, ScheduleKind, Weekday, build_schedule};

use crate::pages::PageSnapshot;

/// What the app is asked.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ScheduleAction {
    /// Run a task now, in the next window that can take it.
    RunNow(String),
    /// Allow (true) or refuse (false) one action that waits, by its id.
    Decide(String, bool),
    /// End a run, by its id.
    Stop(String),
}

/// The action of a form, when it is one for the app.
pub(super) fn action(name: &str, value: &str) -> Option<ScheduleAction> {
    match name {
        "schedule-run" if !value.is_empty() => Some(ScheduleAction::RunNow(value.to_owned())),
        "schedule-allow" if !value.is_empty() => {
            Some(ScheduleAction::Decide(value.to_owned(), true))
        }
        "schedule-skip" if !value.is_empty() => {
            Some(ScheduleAction::Decide(value.to_owned(), false))
        }
        "schedule-stop" if !value.is_empty() => Some(ScheduleAction::Stop(value.to_owned())),
        _ => None,
    }
}

impl PageSnapshot {
    pub(super) fn change_schedule(&mut self, action: &str, field: super::Field<'_>) -> bool {
        if self.guest || !action.starts_with("schedule-") {
            return false;
        }
        let now = crate::app::schedules::now();
        let list = &mut self.preferences.agent.schedules;
        match action {
            "schedule-save" => {
                let mut days = 0u8;
                for day in Weekday::ALL {
                    if field(&format!("day_{}", day.key())) == "on" {
                        days |= 1 << day.index();
                    }
                }
                let id = field("id");
                let taken: Vec<String> = list.iter().map(|task| task.id.clone()).collect();
                let Some(mut task) = build_schedule(
                    &ScheduleForm {
                        id,
                        name: field("name"),
                        prompt: field("prompt"),
                        sites: field("sites"),
                        repeat: field("repeat"),
                        time: field("time"),
                        date: field("date"),
                        days,
                        kind: if field("kind") == "reminder" {
                            ScheduleKind::Reminder
                        } else {
                            ScheduleKind::Task
                        },
                    },
                    now,
                    &taken,
                ) else {
                    return false;
                };
                match list.iter().position(|existing| existing.id == task.id) {
                    Some(at) => {
                        // Saving a task again does not wake one that was paused.
                        task.paused = list[at].paused;
                        list[at] = task;
                    }
                    None if !id.is_empty() => return false,
                    None if list.len() >= MAX_SCHEDULES => return false,
                    None => list.push(task),
                }
            }
            "schedule-delete" => {
                let id = field("value");
                let before = list.len();
                list.retain(|task| task.id != id);
                if list.len() == before {
                    return false;
                }
            }
            "schedule-pause" => {
                // `<id>:pause` or `<id>:resume`.
                let Some((id, how)) = field("value").split_once(':') else {
                    return false;
                };
                let Some(task) = list.iter_mut().find(|task| task.id == id) else {
                    return false;
                };
                match how {
                    "pause" => task.paused = true,
                    "resume" => {
                        task.paused = false;
                        // What came up while it was paused is not run, nor reported, afterwards.
                        task.since = now;
                    }
                    _ => return false,
                }
            }
            _ => return false,
        }
        true
    }
}

/// How a time reads in the form: `08:30`.
pub(crate) fn time_text(hour: u8, minute: u8) -> String {
    format!("{hour:02}:{minute:02}")
}

/// The date of a moment in the form: `2026-12-08`.
pub(crate) fn date_text(moment: Moment) -> String {
    format!("{:04}-{:02}-{:02}", moment.year, moment.month, moment.day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> PageSnapshot {
        crate::pages::snapshot::snapshot(
            &browser_core::Profile::default(),
            false,
            "Test",
            "",
            false,
            true,
        )
    }

    /// The fields of a form as `change_schedule` reads them. Leaked: a test is short.
    fn form(pairs: &[(&'static str, &'static str)]) -> &'static dyn Fn(&str) -> &'static str {
        let pairs: Vec<_> = pairs.to_vec();
        Box::leak(Box::new(move |name: &str| -> &'static str {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map_or("", |(_, value)| *value)
        }))
    }

    const NEW: &[(&str, &str)] = &[
        ("name", "Weather"),
        ("prompt", "What is the weather in Seoul?"),
        ("sites", "weather.example"),
        ("repeat", "weekly"),
        ("time", "08:30"),
        ("day_mon", "on"),
        ("day_fri", "on"),
    ];

    #[test]
    fn a_task_is_added_edited_paused_resumed_and_deleted() {
        let mut snap = snapshot();
        assert!(snap.change_schedule("schedule-save", form(NEW)));
        let tasks = &snap.preferences.agent.schedules;
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].repeat.days(), 0b001_0001);
        let id: &'static str = Box::leak(tasks[0].id.clone().into_boxed_str());
        // Edited in place: same id, new prompt.
        let mut edit: Vec<(&'static str, &'static str)> = NEW.to_vec();
        edit.push(("id", id));
        edit.retain(|(key, _)| *key != "prompt");
        edit.push(("prompt", "Is it raining in Busan?"));
        assert!(snap.change_schedule("schedule-save", form(&edit)));
        assert_eq!(snap.preferences.agent.schedules.len(), 1);
        assert_eq!(
            snap.preferences.agent.schedules[0].prompt,
            "Is it raining in Busan?"
        );
        // Paused: stays paused when saved again.
        let value: &'static str = Box::leak(format!("{id}:pause").into_boxed_str());
        assert!(snap.change_schedule("schedule-pause", form(&[("value", value)])));
        assert!(snap.preferences.agent.schedules[0].paused);
        assert!(snap.change_schedule("schedule-save", form(&edit)));
        assert!(snap.preferences.agent.schedules[0].paused);
        let value: &'static str = Box::leak(format!("{id}:resume").into_boxed_str());
        assert!(snap.change_schedule("schedule-pause", form(&[("value", value)])));
        assert!(!snap.preferences.agent.schedules[0].paused);
        assert!(snap.change_schedule("schedule-delete", form(&[("value", id)])));
        assert!(snap.preferences.agent.schedules.is_empty());
        assert!(!snap.change_schedule("schedule-delete", form(&[("value", id)])));
    }

    #[test]
    fn a_reminder_is_saved_with_no_site() {
        let mut snap = snapshot();
        let mut reminder: Vec<(&'static str, &'static str)> = NEW.to_vec();
        reminder.retain(|(key, _)| *key != "sites");
        reminder.push(("kind", "reminder"));
        assert!(snap.change_schedule("schedule-save", form(&reminder)));
        let saved = &snap.preferences.agent.schedules[0];
        assert!(saved.is_reminder() && saved.sites.is_empty());
    }

    #[test]
    fn a_bad_form_or_an_unknown_task_changes_nothing() {
        let mut snap = snapshot();
        let mut bad: Vec<(&'static str, &'static str)> = NEW.to_vec();
        bad.retain(|(key, _)| *key != "sites");
        assert!(!snap.change_schedule("schedule-save", form(&bad)));
        let mut unknown: Vec<(&'static str, &'static str)> = NEW.to_vec();
        unknown.push(("id", "nope"));
        assert!(!snap.change_schedule("schedule-save", form(&unknown)));
        assert!(!snap.change_schedule("schedule-pause", form(&[("value", "nope:pause")])));
        assert!(!snap.change_schedule("schedule-pause", form(&[("value", "nope")])));
        assert!(snap.preferences.agent.schedules.is_empty());
        // Guest and private windows keep no tasks.
        snap.guest = true;
        assert!(!snap.change_schedule("schedule-save", form(NEW)));
        assert!(snap.preferences.agent.schedules.is_empty());
    }

    #[test]
    fn the_buttons_for_the_app_are_read() {
        assert_eq!(
            action("schedule-run", "s1"),
            Some(ScheduleAction::RunNow("s1".into()))
        );
        assert_eq!(
            action("schedule-allow", "r#1"),
            Some(ScheduleAction::Decide("r#1".into(), true))
        );
        assert_eq!(
            action("schedule-skip", "r#1"),
            Some(ScheduleAction::Decide("r#1".into(), false))
        );
        assert_eq!(
            action("schedule-stop", "r"),
            Some(ScheduleAction::Stop("r".into()))
        );
        assert_eq!(action("schedule-run", ""), None);
        assert_eq!(action("schedule-save", "x"), None);
    }

    #[test]
    fn times_and_dates_read_back_as_the_form_shows_them() {
        assert_eq!(time_text(8, 5), "08:05");
        assert_eq!(
            date_text(Moment::new(2026, 12, 8, 8, 5).unwrap()),
            "2026-12-08"
        );
    }
}
