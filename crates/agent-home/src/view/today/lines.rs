//! The words and the buttons of the Today rail's lines (docs/full-agent-harness.md §3.2, §11.3 W5): each line of the
//! day the harness ordered (`sid_harness::mission::agenda`) says when it is and offers what its section and its source
//! are for.

use sid_harness::mission::agenda::{Item, Kind, LastHow, Section, Source};
use time::UtcOffset;

use crate::{home::TodayAction, when};

/// What a button of a line does.
#[derive(Clone)]
pub(super) enum Act {
    Do(TodayAction),
    /// Puts a request to prepare for the event in the composer, for the person to send or change.
    Prepare(String),
}

pub(super) fn icon(kind: &Kind) -> &'static str {
    match kind {
        Kind::Question | Kind::Fact => "sid",
        Kind::Approval => "bell",
        Kind::Detail => "doc",
        Kind::Handoff | Kind::TakenOver => "hand",
        Kind::Working => "spark",
        Kind::Scheduled => "clock",
        Kind::Event { .. } => "cal",
        Kind::Task { .. } => "repeat",
        Kind::Reminder { .. } => "bell",
    }
}

/// The small line under a line's detail: when it was asked, how long it has worked, when it comes.
pub(super) fn meta(item: &Item, now_ms: u64, offset: UtcOffset) -> String {
    let at = item.at_ms.unwrap_or(now_ms);
    let scheduled = matches!(
        item.source,
        Source::Approval { .. } | Source::TaskRun { .. }
    );
    match (&item.section, &item.kind) {
        (Section::NeedsYou, kind) => {
            let what = match kind {
                Kind::Handoff => "Waiting for you",
                Kind::TakenOver => "You took the tab",
                Kind::Reminder { .. } => "Reminder ·",
                _ if scheduled => "Scheduled task asked",
                _ => "Asked",
            };
            let more = if item.more > 0 {
                format!(" · {} more", item.more)
            } else {
                String::new()
            };
            format!("{what} {}{more}", when::ago(now_ms, at))
        }
        (Section::Running, _) => {
            let what = if scheduled {
                "Scheduled task"
            } else {
                "Working"
            };
            format!("{what} · {}", when::lasted(now_ms, at))
        }
        (_, Kind::Event { all_day }) => {
            when::event(now_ms, at, item.ends_ms.unwrap_or(at), *all_day, offset)
        }
        (Section::Upcoming, _) => when::day_time(now_ms, at, offset),
        (_, Kind::Reminder { paused: true, .. }) => "Paused".to_owned(),
        (_, Kind::Reminder { snoozed: true, .. }) => {
            format!("Snoozed until {}", when::day_time(now_ms, at, offset))
        }
        (_, Kind::Reminder { .. }) => when::day_time(now_ms, at, offset),
        (_, Kind::Task { paused, last }) => {
            let next = match item.at_ms {
                _ if *paused => "Paused".to_owned(),
                Some(next) => format!("Next {}", when::day_time(now_ms, next, offset)),
                None => "Not scheduled".to_owned(),
            };
            let last = match last {
                Some(LastHow::Done) => " · last run done",
                Some(LastHow::Failed) => " · last run failed",
                Some(LastHow::Stopped) => " · last run stopped",
                Some(LastHow::Missed) => " · last run missed",
                None => "",
            };
            format!("{next}{last}")
        }
        _ => String::new(),
    }
}

/// The buttons of a line: the first is the one the line is most for.
pub(super) fn actions(
    item: &Item,
    now_ms: u64,
    offset: UtcOffset,
) -> Vec<(&'static str, Act, bool)> {
    use TodayAction::*;
    match (&item.section, &item.source, &item.kind) {
        (Section::NeedsYou, Source::Approval { .. }, _) => vec![
            ("Allow", Act::Do(Allow), true),
            ("Skip", Act::Do(Skip), false),
        ],
        // A reminder that came: done, put off, or made a mission the person sends.
        (Section::NeedsYou, Source::Reminder { .. }, _) => vec![
            ("Done", Act::Do(Done), true),
            ("In 1 hour", Act::Do(Snooze { tomorrow: false }), false),
            ("Tomorrow", Act::Do(Snooze { tomorrow: true }), false),
            ("Make it a mission", Act::Prepare(item.title.clone()), false),
        ],
        (Section::NeedsYou, _, Kind::TakenOver) => vec![
            ("Give back", Act::Do(GiveBack), true),
            ("Open", Act::Do(Open), false),
        ],
        (Section::NeedsYou, _, _) => vec![("Open", Act::Do(Open), true)],
        (Section::Running, Source::Mission { .. }, _) => vec![
            ("Open", Act::Do(Open), false),
            ("Stop", Act::Do(Stop), false),
        ],
        (Section::Running, _, _) => vec![("Stop", Act::Do(Stop), false)],
        (Section::Upcoming, Source::Event { .. }, Kind::Event { all_day }) => {
            let at = item.at_ms.unwrap_or(now_ms);
            let when = when::event(now_ms, at, item.ends_ms.unwrap_or(at), *all_day, offset);
            vec![(
                "Prepare",
                Act::Prepare(format!("Help me prepare for “{}” ({when}).", item.title)),
                false,
            )]
        }
        (Section::Upcoming, _, _) => vec![("Run now", Act::Do(RunNow), false)],
        (Section::Routines, _, Kind::Task { paused, .. }) => {
            let pause = if *paused {
                ("Resume", Act::Do(Resume), false)
            } else {
                ("Pause", Act::Do(Pause), false)
            };
            vec![("Run now", Act::Do(RunNow), false), pause]
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
#[path = "lines_tests.rs"]
mod tests;
