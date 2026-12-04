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
    if days.is_empty() {
        return card(&row(
            "No agent runs yet",
            "Finished runs appear here with their status and duration.",
            "",
        ));
    }
    days.into_iter()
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
                    &format!("{} · {result} · {} s", entry.time, entry.elapsed_seconds),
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
            group(day, "", &rows)
        })
        .collect()
}
