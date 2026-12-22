//! The timer of a task in the Agent panel.
//!
//! It starts when the person sends a task, and while the task is on it counts in real time, in the
//! panel's header and in a line at the end of the chat. When the task ends, whether it finished,
//! failed or was stopped, the count stops and its length stays in the chat, under the answer, as
//! the time the task took. The moments are read from the clock with `get_current_time`
//! (`crate::clock`), the same reading the agent's `get-current-time` tool gives.

use std::time::Duration;

use gpui::{Div, div, prelude::*, px, rgb};
use serde::{Deserialize, Serialize};

use sid_harness::{
    milestones::Milestones,
    mission::board::Stage,
    thread::{Item, Line},
};

use crate::{
    agent_settings::spend::dollars,
    clock::{CurrentTime, get_current_time},
    icons::icon,
    lively::{ACCENT, MEDIUM, Palette},
    locale::phrase,
};

use super::{Entry, Sidebar};

/// How a task ended, which the line under its answer says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum How {
    #[default]
    Done,
    Failed,
    Stopped,
}

/// The clock of the task on screen.
#[derive(Default)]
pub(super) struct TaskTimer {
    /// When the task began, read from the clock.
    began: Option<CurrentTime>,
    /// When it ended; none while it is on.
    ended: Option<CurrentTime>,
    /// How many lines the chat's thread had when the task began: the run's own come after.
    from: usize,
    /// The stages of its run's plan, as last told; none until a plan is. The chat's mission keeps
    /// the plan of the run before, so it cannot be asked for them.
    stages: Vec<Stage>,
    /// The whole seconds the panel last drew, so that it is drawn again when they change and not
    /// before.
    drawn: u64,
}

impl TaskTimer {
    /// A task begins: the count starts from nothing.
    pub(super) fn start(&mut self, from: usize) {
        self.from = from;
        self.stages.clear();
        self.began = Some(get_current_time());
        self.ended = None;
        self.drawn = 0;
    }

    /// The run told its plan, or what came of a stage of it.
    pub(super) fn plan(&mut self, plan: &Milestones) {
        let stages = plan.items.iter().map(|item| Stage {
            title: item.title.clone(),
            state: item.state,
        });
        self.stages = stages.collect();
    }

    /// The stages of the plan of the run that is on.
    pub(super) fn stages(&self) -> &[Stage] {
        &self.stages
    }

    /// Whether a task is being counted.
    pub(super) fn running(&self) -> bool {
        self.began.is_some() && self.ended.is_none()
    }

    /// The task ends: the count stops, and says how long it was. Nothing when no task was being
    /// counted, so that a task ends once however many ways it is told of.
    pub(super) fn stop(&mut self) -> Option<Duration> {
        let began = self.began.as_ref().filter(|_| self.ended.is_none())?;
        let now = get_current_time();
        let length = now.since(began);
        self.ended = Some(now);
        Some(length)
    }

    /// The entry of the chat that says how long the task took, made as the task ends and not
    /// again: none when no task was being counted.
    pub(super) fn took(&mut self, how: How, cost: f64) -> Option<Entry> {
        let length = self.stop()?;
        Some(Entry::Took {
            millis: u64::try_from(length.as_millis()).unwrap_or(u64::MAX),
            how,
            cost,
            stages: std::mem::take(&mut self.stages),
        })
    }

    /// How long the task has gone: up to now while it is on, up to its end after.
    pub(super) fn elapsed(&self) -> Option<Duration> {
        let began = self.began.as_ref()?;
        Some(self.ended.unwrap_or_else(get_current_time).since(began))
    }

    /// Whether the count has moved on to another whole second since the panel last drew it.
    pub(super) fn moved(&mut self) -> bool {
        if !self.running() {
            return false;
        }
        let seconds = self.elapsed().map_or(0, |length| length.as_secs());
        std::mem::replace(&mut self.drawn, seconds) != seconds
    }
}

/// A stopwatch's face for the whole seconds: `0:42`, `12:05`, `1:02:05`.
pub(super) fn face(seconds: u64) -> String {
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// A length of time in words, in the person's language: `2.3s` below ten seconds, then `42s`,
/// `1m 23s`, `1h 2m 5s`.
pub(super) fn in_words(length: Duration) -> String {
    let seconds = length.as_secs();
    let (hours, minutes, rest) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        phrase("{}h {}m {}s", &[&hours, &minutes, &rest])
    } else if minutes > 0 {
        phrase("{}m {}s", &[&minutes, &rest])
    } else if seconds < 10 {
        // Tenths, cut and not rounded: nine and nine tenths is not yet ten.
        let tenths = length.as_millis() / 100;
        phrase("{}s", &[&format!("{}.{}", tenths / 10, tenths % 10)])
    } else {
        phrase("{}s", &[&rest])
    }
}

/// What the line under the answer of a task that took `length` says.
pub(super) fn took_text(length: Duration, how: How) -> String {
    let length = in_words(length);
    match how {
        How::Done => phrase("Took {}", &[&length]),
        How::Failed => phrase("Failed after {}", &[&length]),
        How::Stopped => phrase("Stopped after {}", &[&length]),
    }
}

/// What the task's run counted it cost: the endings of the runs in the lines it added to the
/// chat's thread (`from` on), as the harness wrote them.
pub(super) fn run_cost(lines: &[Line], from: usize) -> f64 {
    lines
        .iter()
        .skip(from)
        .filter_map(|line| match &line.item {
            Item::Agent { cost, .. } => Some(*cost),
            _ => None,
        })
        .sum()
}

/// The line under the answer of a task that has ended: how long it took, from its start to its
/// end, and what it cost when its run counted a cost.
pub(super) fn took_row(palette: Palette, length: Duration, how: How, cost: f64) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(rgb(palette.muted))
        .child(icon("timer", 13., palette.muted))
        .child(took_text(length, how))
        .when(cost > 0., |row| {
            row.child("·").child(
                div()
                    .font_weight(MEDIUM)
                    .text_color(rgb(palette.ink))
                    .child(dollars(cost)),
            )
        })
}

/// The count of the task that is on, a stopwatch at the end of the chat.
pub(super) fn live_row(palette: Palette, length: Duration) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(rgb(palette.muted))
        .child(icon("timer", 13., ACCENT))
        .child(
            div()
                .font_weight(MEDIUM)
                .text_color(rgb(ACCENT))
                .child(face(length.as_secs())),
        )
}

impl Sidebar {
    /// A task begins, and its count with it.
    pub(super) fn begin_task(&mut self) {
        self.timer.start(self.chat.snapshot().len());
    }

    /// The task on screen ends: its count stops, and the chat says how long it took, under the
    /// answer. A task that is not being counted leaves nothing.
    pub(super) fn end_task(&mut self, how: How) {
        let cost = run_cost(&self.chat.snapshot(), self.timer.from);
        if let Some(entry) = self.timer.took(how, cost) {
            self.append(entry);
            // The header asks again what the key spent, when it is next drawn.
            self.spend_due.set(true);
        }
    }

    /// What the panel's header says of the task's count, once a second: none when no task is on.
    pub(super) fn count(&self) -> Option<String> {
        self.timer
            .running()
            .then(|| self.timer.elapsed())
            .flatten()
            .map(|length| face(length.as_secs()))
    }

    /// The clock of the panel, asked as the window polls: whether it is to be drawn again, because
    /// the count has moved to another second, or because the word that a copy was made has run its
    /// time.
    pub(crate) fn tick(&mut self) -> bool {
        let counted = self.timer.moved();
        let copied = self.expire_copied();
        (counted || copied) && self.open
    }
}

#[cfg(test)]
mod tests {
    use sid_harness::milestones::State;

    use super::{super::entry::tests::plan, *};

    #[test]
    fn a_task_costs_what_the_endings_of_its_own_runs_say() {
        let line = |run: &str, json: &str| {
            Line::from_json(&format!(
                r#"{{"v":1,"ts":"2026-12-21T10:00:00Z","run":"{run}",{json}}}"#
            ))
            .unwrap()
        };
        let lines = vec![
            line("r1", r#""t":"user","text":"first""#),
            line(
                "r1",
                r#""t":"agent","status":"done","text":"one","cost":0.5"#,
            ),
            line("r2", r#""t":"user","text":"second""#),
            line(
                "r2",
                r#""t":"agent","status":"done","text":"two","cost":0.0125"#,
            ),
        ];
        assert_eq!(run_cost(&lines, 2), 0.0125, "only the lines the task added");
        assert_eq!(run_cost(&lines, 0), 0.5125);
        assert_eq!(
            run_cost(&lines, 4),
            0.,
            "a task whose run wrote no ending cost nothing known"
        );
    }

    #[test]
    fn a_count_runs_while_the_task_is_on_and_stops_with_it() {
        let mut timer = TaskTimer::default();
        assert!(!timer.running());
        assert_eq!(
            timer.elapsed(),
            None,
            "before any task there is nothing to count"
        );
        assert_eq!(timer.stop(), None);
        timer.start(0);
        assert!(timer.running());
        std::thread::sleep(Duration::from_millis(20));
        let on = timer.elapsed().expect("the count is on");
        assert!(on >= Duration::from_millis(20));
        let length = timer.stop().expect("a task that is on ends with a length");
        assert!(length >= on);
        assert!(!timer.running());
        // The count stands where the task ended, however long the panel is looked at after.
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(timer.elapsed(), Some(length));
        // And the task ends once.
        assert_eq!(timer.stop(), None);
        // The next task counts from nothing.
        timer.start(0);
        assert!(timer.elapsed().unwrap() < length + Duration::from_secs(1));
        assert!(timer.running());
    }

    #[test]
    fn a_task_begins_without_a_plan_however_the_one_before_it_went() {
        let mut timer = TaskTimer::default();
        timer.start(0);
        timer.plan(&plan(&[("Find lamps", State::Now)]));
        assert_eq!(timer.stages().len(), 1);
        timer.start(0);
        assert!(timer.stages().is_empty());
    }

    #[test]
    fn a_task_leaves_the_line_of_how_long_it_took_once() {
        let mut timer = TaskTimer::default();
        assert!(timer.took(How::Done, 0.).is_none(), "no task, no line");
        timer.start(0);
        std::thread::sleep(Duration::from_millis(15));
        let Some(Entry::Took { millis, how, .. }) = timer.took(How::Stopped, 0.) else {
            panic!("a task that is on leaves its length");
        };
        assert!((15..5_000).contains(&millis), "{millis} ms");
        assert_eq!(how, How::Stopped);
        // A task is ended by a finish, a stop, a failure; whichever comes second leaves nothing.
        assert!(timer.took(How::Failed, 0.).is_none());
    }

    #[test]
    fn the_panel_is_drawn_again_only_when_the_second_changes() {
        let mut timer = TaskTimer::default();
        assert!(!timer.moved(), "nothing is counted");
        timer.start(0);
        assert!(!timer.moved(), "the first second has not come");
        // A count that was last drawn at an earlier second has moved on.
        timer.drawn = 41;
        assert!(timer.moved());
        assert!(!timer.moved(), "once drawn at that second, not again");
    }

    #[test]
    fn a_stopwatch_reads_minutes_and_seconds_then_hours() {
        assert_eq!(face(0), "0:00");
        assert_eq!(face(9), "0:09");
        assert_eq!(face(42), "0:42");
        assert_eq!(face(83), "1:23");
        assert_eq!(face(725), "12:05");
        assert_eq!(face(3725), "1:02:05");
        assert_eq!(face(36000), "10:00:00");
    }

    #[test]
    fn a_length_of_time_is_told_in_words_with_the_tenths_of_a_short_one() {
        let secs = Duration::from_secs;
        assert_eq!(in_words(Duration::from_millis(2300)), "2.3s");
        assert_eq!(in_words(Duration::from_millis(9990)), "9.9s");
        assert_eq!(in_words(Duration::from_millis(40)), "0.0s");
        assert_eq!(in_words(secs(10)), "10s");
        assert_eq!(in_words(secs(59)), "59s");
        assert_eq!(in_words(secs(83)), "1m 23s");
        assert_eq!(in_words(secs(3600)), "1h 0m 0s");
        assert_eq!(in_words(secs(3725)), "1h 2m 5s");
        assert_eq!(took_text(secs(83), How::Done), "Took 1m 23s");
        assert_eq!(took_text(secs(83), How::Failed), "Failed after 1m 23s");
        assert_eq!(took_text(secs(5), How::Stopped), "Stopped after 5.0s");
    }
}
