//! The timer of a task in the Agent panel, with what the task has cost.
//!
//! It starts when the person sends a task. While the task is on, how long it has gone and what its
//! run has cost so far (`spent.rs`) are in the panel's header, and in the chat where the time it
//! took will stand: at the foot of the card of its run, or at the end of the chat. When the task
//! ends, whether it finished, failed or was stopped, the count stops and stays in the chat as what
//! the task took. The moments are read from the clock with `get_current_time` (`crate::clock`),
//! the same reading the agent's `get-current-time` tool gives.

use std::{path::Path, time::Duration};

use design_tokens::text;
use gpui::{Context, Div, div, prelude::*, px, rgb};
use serde::{Deserialize, Serialize};

use sid_harness::{
    milestones::Milestones,
    mission::board::Stage,
    thread::{Item, Line},
};

use crate::{
    agent_settings::{AgentHub, spend::dollars},
    chrome::RailMode,
    clock::{CurrentTime, get_current_time},
    icons::icon,
    lively::{MEDIUM, Palette},
    locale::phrase,
    window::BrowserWindow,
};

use super::{Chat, Entry, Sidebar, spent::Spent};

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
    /// What its run has cost, as far as that is known.
    spent: Spent,
    /// The whole seconds the panel last drew, so that it is drawn again when they change and not
    /// before.
    drawn: u64,
}

/// What a task has come to: so far while it is on, and in all once it is over.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Count {
    /// How long it has gone, in whole seconds.
    pub(super) seconds: u64,
    /// In dollars, and nothing while no cost is known, as on a plan that has none.
    pub(super) cost: f64,
}

impl Count {
    /// The time, on a stopwatch's face.
    pub(super) fn time(self) -> String {
        face(self.seconds)
    }

    /// The cost, when one is known.
    pub(super) fn money(self) -> Option<String> {
        (self.cost > 0.).then(|| dollars(self.cost))
    }

    /// Both, in a line of figures alone, which reads the same in every language.
    pub(super) fn words(self) -> String {
        match self.money() {
            Some(money) => format!("{} · {money}", self.time()),
            None => self.time(),
        }
    }
}

impl TaskTimer {
    /// A task begins: the count starts from nothing.
    pub(super) fn start(&mut self, from: usize) {
        self.from = from;
        self.stages.clear();
        self.spent = Spent::default();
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
        self.spent.settle(cost);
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

    /// The count goes on: whether it has moved on since it was last asked. What the run has cost is
    /// read with every second of it, and no more once the task is over. The task is one of `chat`,
    /// and runs are kept in `runs`.
    fn tick(&mut self, chat: &Chat, runs: &Path) -> bool {
        let moved = self.moved();
        if moved {
            let from = self.from;
            self.spent
                .read(|| run_from(&chat.snapshot(), from).map(|run| runs.join(run)));
        }
        moved
    }

    /// What the task has come to; nothing before there was one.
    pub(super) fn count(&self) -> Option<Count> {
        Some(Count {
            seconds: self.elapsed()?.as_secs(),
            cost: self.spent.cost(),
        })
    }
}

/// The run of a task whose lines are those of the chat's thread from `from` on: the first of them
/// is what the person asked. A run they stopped before it may still add its own end to them.
fn run_from(lines: &[Line], from: usize) -> Option<&str> {
    let mut own = lines.iter().skip(from);
    own.find(|line| matches!(line.item, Item::User { .. }))
        .map(|line| line.run.as_str())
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
            row.child("·").child(figure(dollars(cost), palette.ink))
        })
}

/// What the task that is on has come to so far, where the line of `took_row` will stand: a
/// stopwatch, and beside it the cost, once there is one.
pub(super) fn live_row(palette: Palette, count: Count) -> Div {
    let accent = palette.accent_ink();
    text::steady(div())
        .flex()
        .items_center()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(rgb(palette.muted))
        .child(icon("timer", 13., accent))
        .child(figure(count.time(), accent))
        .when_some(count.money(), |row, money| {
            row.child("·").child(figure(money, palette.ink))
        })
}

fn figure(text: String, ink: u32) -> Div {
    div().font_weight(MEDIUM).text_color(rgb(ink)).child(text)
}

impl Sidebar {
    /// A task begins, and its count with it.
    pub(super) fn begin_task(&mut self) {
        self.timer.start(self.chat.snapshot().len());
    }

    /// The task on screen ends: its count stops, and the chat says how long it took, under the
    /// answer. A task that is not being counted leaves nothing. A run that was stopped does not
    /// tell what it cost, so that is what it had come to by then.
    pub(super) fn end_task(&mut self, how: How) {
        self.timer.spent.read(|| None);
        let told = run_cost(&self.chat.snapshot(), self.timer.from);
        let cost = told.max(self.timer.spent.cost());
        if let Some(entry) = self.timer.took(how, cost) {
            self.append(entry);
            // The header asks again what the key spent, when it is next drawn.
            self.spend_due.set(true);
        }
    }

    /// What the task on screen has come to while it is on: none when no task is.
    pub(super) fn count(&self) -> Option<Count> {
        self.timer.running().then(|| self.timer.count()).flatten()
    }

    /// What the tasks of the chat on screen cost, as their runs counted it, with what the one that
    /// is on has cost so far.
    pub(super) fn chat_cost(&self) -> f64 {
        let over = self.transcript.iter().map(|entry| match entry {
            Entry::Took { cost, .. } => *cost,
            _ => 0.,
        });
        over.chain(self.count().map(|count| count.cost)).sum()
    }

    /// The clock of the panel, asked as the window polls: whether what it shows is another, because
    /// the count on screen has moved to another second, or because the word that a copy was made, or
    /// what came of a press on a file, has been said long enough. The tasks of the chats out of sight
    /// are counted as well, their runs being kept in `runs` too.
    fn tick(&mut self, runs: &Path) -> bool {
        let mut counted = false;
        for (at, (timer, chat)) in self.every_timer().enumerate() {
            counted |= timer.tick(chat, runs) && at == 0;
        }
        let copied = self.expire_copied();
        let told = self.expire_told();
        counted || copied || told
    }
}

impl BrowserWindow {
    /// Counts the tasks of the window's chats, as it polls, and draws again what shows the count: the
    /// panel, and the agent's card in the tab sidebar.
    pub(crate) fn tick_agent(&mut self, cx: &mut Context<Self>) {
        let runs = cx.global::<AgentHub>().runs_folder();
        let rail = RailMode::of(&self.profile, self.profile.horizontal_tabs);
        if self.sidebar.tick(&runs) && (self.sidebar.open || rail == RailMode::Expanded) {
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests;
