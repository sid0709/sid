//! Scheduled agent runs: the tasks a person saves (a prompt, when it comes up, the sites it may
//! use), the date maths that says which occurrences are to run, the rule for what a run that nobody
//! is watching may do, and the state the runs leave behind. The app starts the runs; none of this
//! reads the clock or touches a page.

mod form;
mod moment;
mod policy;
mod reminders;
mod repeat;
mod state;
mod task;

pub use form::{Form, build, parse_time, unique_id};
pub use moment::{Moment, Weekday};
pub use policy::{
    Ask, Refusal, Step, Verdict, address_allowed, judge, site_host, start_address, web_host,
};
pub use reminders::Reminded;
pub use repeat::{Due, GRACE_MINUTES, MAX_SCHEDULES, Repeat, Schedule, ScheduleKind, due};
pub use state::{Approval, RunRecord, RunStatus, ScheduleState, clip, lenient};

#[cfg(test)]
mod tests {
    use crate::Profile;

    use super::*;

    fn task(id: &str) -> Schedule {
        Schedule {
            id: id.into(),
            name: "Weather".into(),
            prompt: "What is the weather in Seoul today?".into(),
            repeat: Repeat::Weekdays { hour: 8, minute: 0 },
            paused: false,
            since: Moment::new(2026, 12, 6, 12, 0).unwrap(),
            sites: vec!["weather.example".into()],
            kind: ScheduleKind::Task,
        }
    }

    #[test]
    fn a_windows_scheduled_tasks_are_committed_and_another_windows_are_left_alone() {
        let previous = Profile::default();
        assert!(previous.preferences.agent.schedules.is_empty());
        let mut edited = previous.clone();
        edited.preferences.agent.schedules.push(task("a"));
        let mut stored = previous.clone();
        assert!(stored.apply_changes(&previous, &edited));
        assert_eq!(stored.preferences.agent.schedules, [task("a")]);
        // A window that never touched them leaves them alone.
        let mut other = stored.clone();
        other.preferences.warn_on_quit = !other.preferences.warn_on_quit;
        assert!(stored.apply_changes(&edited, &other));
        assert_eq!(stored.preferences.agent.schedules, [task("a")]);
        // Pausing is a change of its own.
        let mut paused = stored.clone();
        paused.preferences.agent.schedules[0].paused = true;
        assert!(stored.apply_changes(&edited, &paused));
        assert!(stored.preferences.agent.schedules[0].paused);
    }

    #[test]
    fn a_windows_recorded_routines_are_committed_and_a_profile_from_before_has_none() {
        let previous = Profile::default();
        assert!(previous.preferences.agent.routines.is_empty());
        let older: Profile = serde_json::from_str(r#"{"preferences":{"agent":{}}}"#).unwrap();
        assert!(older.preferences.agent.routines.is_empty());
        let routine = crate::Routine::record(
            "Look at the news",
            "https://news.example/",
            vec![crate::RoutineStep {
                action: crate::RoutineAction::Navigate {
                    url: "https://news.example/".into(),
                },
                page: String::new(),
            }],
            Moment::new(2026, 12, 6, 12, 0).unwrap(),
            &[],
        )
        .unwrap();
        let mut edited = previous.clone();
        edited.preferences.agent.routines.push(routine.clone());
        let mut stored = previous.clone();
        assert!(stored.apply_changes(&previous, &edited));
        assert_eq!(stored.preferences.agent.routines, [routine]);
    }

    #[test]
    fn a_task_saved_before_reminders_reads_as_a_task() {
        let mut saved = serde_json::to_value(task("a")).unwrap();
        saved.as_object_mut().unwrap().remove("kind");
        let read: Schedule = serde_json::from_value(saved).unwrap();
        assert_eq!(read.kind, ScheduleKind::Task);
        assert_eq!(read, task("a"));
    }

    #[test]
    fn a_profile_from_before_scheduled_tasks_reads_with_none() {
        let older: Profile = serde_json::from_str("{}").unwrap();
        assert!(older.preferences.agent.schedules.is_empty());
        let older: Profile = serde_json::from_str(r#"{"preferences":{"agent":{}}}"#).unwrap();
        assert!(older.preferences.agent.schedules.is_empty());
    }

    #[test]
    fn a_task_this_version_cannot_read_does_not_take_the_profile_with_it() {
        let good = serde_json::to_value(task("a")).unwrap();
        let future = serde_json::json!({
            "id": "z",
            "repeat": { "kind": "fortnightly", "hour": 8 },
        });
        let text = serde_json::json!({
            "preferences": { "agent": { "schedules": [good, future, 7] } }
        })
        .to_string();
        let profile: Profile = serde_json::from_str(&text).unwrap();
        assert_eq!(profile.preferences.agent.schedules, [task("a")]);
    }
}
