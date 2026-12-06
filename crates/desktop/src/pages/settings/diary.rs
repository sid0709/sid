use std::collections::BTreeMap;

use browser_core::{DiaryEntry, RunOutcome};

use super::{PageSnapshot, controls::*};

pub(super) fn page(snap: &PageSnapshot) -> String {
    if snap.guest {
        return card(&row(
            "Guest session",
            "Agent activity is recorded in regular profiles.",
            "",
        ));
    }
    let mut days: BTreeMap<&str, Vec<&DiaryEntry>> = BTreeMap::new();
    for entry in snap.diary.iter().rev() {
        days.entry(&entry.day).or_default().push(entry);
    }
    let history = card(&row_link(
        "Steps and screens of each run",
        "What the agent saw, said and did at each step.",
        "sid://settings/system/runs",
    ));
    if days.is_empty() {
        return history
            + &card(&row(
                "No agent runs yet",
                "Finished runs appear here with their status and duration.",
                "",
            ));
    }
    let days: String = days
        .into_iter()
        .rev()
        .map(|(day, entries)| {
            let mut rows = String::new();
            for entry in entries {
                let title = if entry.full_agent {
                    "Full Agent"
                } else {
                    "Agent Panel"
                };
                let result = match entry.outcome {
                    RunOutcome::Completed => "Completed",
                    RunOutcome::Failed => "Failed",
                    RunOutcome::Stopped => "Stopped",
                };
                rows.push_str(&row(
                    title,
                    phrase(
                        "{} · {} · {} s",
                        &[
                            &entry.time,
                            &crate::locale::t(result),
                            &entry.elapsed_seconds,
                        ],
                    ),
                    "",
                ));
            }
            rows.push_str(&row(
                "Delete this day",
                "",
                &confirm(
                    "diary-delete",
                    day,
                    "diary",
                    "Delete",
                    "Delete this day’s entries?",
                ),
            ));
            group(data(day), "", &rows)
        })
        .collect();
    history + &days
}
