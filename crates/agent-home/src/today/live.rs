//! The Today rail on the day the app hands in (docs/full-agent-harness.md §3.2, §11.3 W5): the sections the harness
//! ordered (`sid_harness::mission::agenda`), each line with what the person can do with it, and an empty section
//! that says how to fill it.

use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{AnyElement, Context, Div, FontWeight, IntoElement, SharedString, div, prelude::*, px};
use sid_harness::mission::agenda::{Item, Kind, LastHow, Section, Source};
use time::UtcOffset;

use super::when;
use crate::{
    AgentHome,
    assets::sf_icon,
    home::{SettingsPage, TodayAction},
    theme::SfTheme,
};

/// The most moments today's timeline marks.
const MARKERS: usize = 4;

/// What a button of a line does.
#[derive(Clone)]
enum Act {
    Do(TodayAction),
    /// Puts a request to prepare for the event in the prompt, for the person to send or change.
    Prepare(String),
}

/// The rail's lines: each section under its header, in the order the harness gave them.
pub(super) fn lines(home: &AgentHome, theme: SfTheme, cx: &Context<AgentHome>) -> Vec<AnyElement> {
    let Some(day) = home.live_day() else {
        return Vec::new();
    };
    let (now_ms, offset) = (now_ms(), offset());
    let mut lines = Vec::new();
    for section in [
        Section::NeedsYou,
        Section::Running,
        Section::Upcoming,
        Section::Reminders,
        Section::Routines,
    ] {
        let items: Vec<&Item> = day
            .items
            .iter()
            .filter(|item| item.section == section)
            .collect();
        // What waits and what works show only when there is some.
        if items.is_empty() && matches!(section, Section::NeedsYou | Section::Running) {
            continue;
        }
        lines.push(header(section, items.len(), theme).into_any_element());
        if items.is_empty() {
            lines.push(empty(section, day.calendar, theme, cx).into_any_element());
        }
        lines.extend(
            items
                .into_iter()
                .map(|item| row(item, now_ms, offset, theme, cx).into_any_element()),
        );
    }
    lines
}

/// The moments of today the timeline marks: what comes up today, at most [`MARKERS`].
pub(super) fn markers(home: &AgentHome) -> Vec<(f64, SharedString)> {
    let Some(day) = home.live_day() else {
        return Vec::new();
    };
    let (now_ms, offset) = (now_ms(), offset());
    day.items
        .iter()
        .filter(|item| {
            item.section == Section::Upcoming && !matches!(item.kind, Kind::Event { all_day: true })
        })
        .filter_map(|item| {
            let at = item.at_ms?;
            let minute = when::minute_today(now_ms, at, offset)?;
            Some((minute, SharedString::from(when::clock(at, offset))))
        })
        .take(MARKERS)
        .collect()
}

fn header(section: Section, count: usize, theme: SfTheme) -> Div {
    let name = match section {
        Section::NeedsYou => "NEEDS YOU",
        Section::Running => "RUNNING",
        Section::Upcoming => "UPCOMING",
        Section::Reminders => "REMINDERS",
        Section::Routines => "ROUTINES",
    };
    div()
        .px(px(8.0))
        .pt(px(12.0))
        .pb(px(6.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.ink3)
        .child(name)
        .when(section == Section::NeedsYou, |header| {
            header.child(
                div()
                    .px(px(6.0))
                    .rounded(px(8.0))
                    .bg(theme.accs)
                    .text_color(theme.acc)
                    .child(SharedString::from(count.to_string())),
            )
        })
}

/// An empty Upcoming, Reminders or Routines, saying what would fill it and where.
fn empty(section: Section, calendar: bool, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let (text, link) = match section {
        Section::Upcoming => (
            "Nothing in the next two days.",
            (!calendar).then_some(("Connect Google Calendar", SettingsPage::Apps)),
        ),
        Section::Reminders => (
            "No reminders. Ask Sid to remind you of something, or add one.",
            Some(("Add a reminder", SettingsPage::Tasks)),
        ),
        _ => (
            "No scheduled tasks yet.",
            Some(("Schedule a task", SettingsPage::Tasks)),
        ),
    };
    div()
        .px(px(8.0))
        .pb(px(8.0))
        .flex()
        .flex_col()
        .gap(px(4.0))
        .text_size(px(12.0))
        .text_color(theme.ink3)
        .child(text)
        .children(link.map(|(words, page)| {
            div()
                .id(SharedString::from(format!("today-settings-{words}")))
                .flex()
                .text_color(theme.acc)
                .font_weight(FontWeight::SEMIBOLD)
                .cursor_pointer()
                .hover(|link| link.opacity(0.8))
                .on_click(cx.listener(move |home, _, _, cx| home.open_settings(page, cx)))
                .child(SharedString::from(format!("{words} →")))
        }))
}

fn row(
    item: &Item,
    now_ms: u64,
    offset: UtcOffset,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let key = item.key();
    let accent = item.section == Section::NeedsYou;
    div()
        .flex_none()
        .flex()
        .items_start()
        .gap(px(11.0))
        .px(px(8.0))
        .py(px(10.0))
        .rounded(px(14.0))
        .hover(move |row| row.bg(theme.glass2))
        .child(
            div()
                .size(px(32.0))
                .mt(px(2.0))
                .flex_none()
                .rounded(px(11.0))
                .flex()
                .items_center()
                .justify_center()
                .bg(if accent { theme.accs } else { theme.glass2 })
                .when(!accent, |tile| tile.border_1().border_color(theme.hair))
                .child(sf_icon(
                    icon(&item.kind),
                    15.0,
                    if accent { theme.acc } else { theme.ink2 },
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(13.0))
                        .line_height(px(17.0))
                        .text_color(theme.ink)
                        .truncate()
                        .child(SharedString::from(item.title.clone())),
                )
                .when(!item.detail.is_empty(), |body| {
                    body.child(
                        div()
                            .mt(px(2.0))
                            .text_size(px(12.0))
                            .line_height(px(16.0))
                            .text_color(theme.ink2)
                            .line_clamp(2)
                            .child(SharedString::from(item.detail.clone())),
                    )
                })
                .child(
                    div()
                        .mt(px(4.0))
                        .text_size(px(11.0))
                        .line_height(px(15.0))
                        .text_color(theme.ink3)
                        .child(SharedString::from(meta(item, now_ms, offset))),
                )
                .child(
                    div().mt(px(7.0)).flex().flex_wrap().gap(px(6.0)).children(
                        actions(item, now_ms, offset)
                            .into_iter()
                            .map(|(words, act, primary)| {
                                button(&key, &item.source, words, act, primary, theme, cx)
                            }),
                    ),
                ),
        )
}

fn button(
    key: &str,
    source: &Source,
    words: &'static str,
    act: Act,
    primary: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let source = source.clone();
    div()
        .id(SharedString::from(format!("today-{key}-{words}")))
        .h(px(25.0))
        .px(px(9.0))
        .rounded(px(9.0))
        .flex()
        .items_center()
        .text_size(px(11.0))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .when(primary, |button| {
            button
                .bg(theme.accs)
                .border_1()
                .border_color(theme.accm)
                .text_color(theme.acc)
                .hover(move |style| style.bg(theme.accm))
        })
        .when(!primary, |button| {
            button
                .bg(theme.glass2)
                .border_1()
                .border_color(theme.hair)
                .text_color(theme.ink2)
                .hover(move |style| style.text_color(theme.ink))
        })
        .on_click(cx.listener(move |home, _, window, cx| match &act {
            Act::Do(action) => home.act_on_today(&source, *action, cx),
            Act::Prepare(goal) => home.prepare_for(goal.clone(), window, cx),
        }))
        .child(words)
}

fn icon(kind: &Kind) -> &'static str {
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
fn meta(item: &Item, now_ms: u64, offset: UtcOffset) -> String {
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
fn actions(item: &Item, now_ms: u64, offset: UtcOffset) -> Vec<(&'static str, Act, bool)> {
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

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

fn offset() -> UtcOffset {
    sid_harness::tools::clock::local_now().offset()
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;
