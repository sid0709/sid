//! What Settings > Agent > Recorded routines asks: renaming, deleting and importing a routine
//! change the profile's preferences (as every setting does); replaying one and turning it into a
//! prompt are for the window.

use browser_core::{MAX_ROUTINES, Routine, RoutineImportError};

use crate::pages::PageSnapshot;

/// What the window is asked.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum RoutineAction {
    /// Replay a routine, in front of the person.
    Replay(String),
    /// Put a routine in the agent's box as a prompt.
    Prompt(String),
    /// End the replay that is going on.
    StopReplay,
}

/// The action of a form, when it is one for the window.
pub(super) fn action(name: &str, value: &str) -> Option<RoutineAction> {
    match name {
        "routine-replay" if !value.is_empty() => Some(RoutineAction::Replay(value.to_owned())),
        "routine-prompt" if !value.is_empty() => Some(RoutineAction::Prompt(value.to_owned())),
        "routine-stop" => Some(RoutineAction::StopReplay),
        _ => None,
    }
}

impl PageSnapshot {
    pub(super) fn change_routine(&mut self, action: &str, field: super::Field<'_>) -> bool {
        if self.guest || !action.starts_with("routine-") {
            return false;
        }
        let now = crate::app::schedules::now();
        let list = &mut self.preferences.agent.routines;
        match action {
            "routine-rename" => {
                let name = field("name").trim();
                if name.is_empty() || name.chars().count() > 80 {
                    return false;
                }
                let Some(routine) = list.iter_mut().find(|routine| routine.id == field("id"))
                else {
                    return false;
                };
                routine.name = name.to_owned();
            }
            "routine-delete" => {
                let id = field("value");
                let before = list.len();
                list.retain(|routine| routine.id != id);
                if list.len() == before {
                    return false;
                }
            }
            "routine-import" => {
                if list.len() >= MAX_ROUTINES {
                    return false;
                }
                let taken: Vec<String> = list.iter().map(|routine| routine.id.clone()).collect();
                match Routine::import(field("text"), now, &taken) {
                    Ok(routine) => list.push(routine),
                    Err(
                        RoutineImportError::NotARoutine
                        | RoutineImportError::TooNew
                        | RoutineImportError::Empty,
                    ) => return false,
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use browser_core::{Moment, RoutineAction as Do, RoutineStep, RoutineTarget};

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

    fn form(pairs: &[(&'static str, &'static str)]) -> &'static dyn Fn(&str) -> &'static str {
        let pairs: Vec<_> = pairs.to_vec();
        Box::leak(Box::new(move |name: &str| -> &'static str {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map_or("", |(_, value)| *value)
        }))
    }

    fn exported() -> &'static str {
        let routine = Routine::record(
            "Tea",
            "https://tea.example/",
            vec![
                RoutineStep {
                    action: Do::Navigate {
                        url: "https://tea.example/".into(),
                    },
                    page: String::new(),
                },
                RoutineStep {
                    action: Do::Type {
                        target: RoutineTarget {
                            role: "textbox".into(),
                            name: "Password".into(),
                            input: "password".into(),
                            ..RoutineTarget::default()
                        },
                        text: "hunter2".into(),
                        secret: false,
                    },
                    page: String::new(),
                },
            ],
            Moment::new(2026, 12, 6, 12, 0).unwrap(),
            &[],
        )
        .unwrap();
        Box::leak(routine.export().into_boxed_str())
    }

    #[test]
    fn a_routine_is_imported_renamed_and_deleted() {
        let mut snap = snapshot();
        assert!(snap.change_routine("routine-import", form(&[("text", exported())])));
        let routines = &snap.preferences.agent.routines;
        assert_eq!(routines.len(), 1);
        let id: &'static str = Box::leak(routines[0].id.clone().into_boxed_str());
        assert!(snap.change_routine(
            "routine-rename",
            form(&[("id", id), ("name", "Evening tea")])
        ));
        assert_eq!(snap.preferences.agent.routines[0].name, "Evening tea");
        assert!(!snap.change_routine("routine-rename", form(&[("id", id), ("name", "  ")])));
        assert!(!snap.change_routine("routine-rename", form(&[("id", "nope"), ("name", "x")])));
        assert!(snap.change_routine("routine-delete", form(&[("value", id)])));
        assert!(snap.preferences.agent.routines.is_empty());
        assert!(!snap.change_routine("routine-delete", form(&[("value", id)])));
    }

    #[test]
    fn what_is_not_a_routine_is_refused_and_a_private_window_keeps_none() {
        let mut snap = snapshot();
        assert!(!snap.change_routine("routine-import", form(&[("text", "hello")])));
        assert!(!snap.change_routine("routine-import", form(&[("text", "")])));
        assert!(snap.preferences.agent.routines.is_empty());
        snap.guest = true;
        assert!(!snap.change_routine("routine-import", form(&[("text", exported())])));
    }

    #[test]
    fn an_imported_routine_keeps_no_secret_and_gets_an_id_of_this_profile() {
        let mut snap = snapshot();
        assert!(snap.change_routine("routine-import", form(&[("text", exported())])));
        assert!(snap.change_routine("routine-import", form(&[("text", exported())])));
        let routines = &snap.preferences.agent.routines;
        assert_ne!(routines[0].id, routines[1].id);
        assert!(!routines[0].export().contains("hunter2"));
    }

    #[test]
    fn the_buttons_for_the_window_are_read() {
        assert_eq!(
            action("routine-replay", "r1"),
            Some(RoutineAction::Replay("r1".into()))
        );
        assert_eq!(
            action("routine-prompt", "r1"),
            Some(RoutineAction::Prompt("r1".into()))
        );
        assert_eq!(action("routine-stop", ""), Some(RoutineAction::StopReplay));
        assert_eq!(action("routine-replay", ""), None);
        assert_eq!(action("routine-delete", "r1"), None);
    }
}
