//! The steps on the card of a run: the stages of its plan when it has one, else what it said it does, one after the
//! other. While it is on, what it does now stands under the step it is at.

use gpui::{AnyElement, SharedString};
use sid_harness::milestones::State;

use super::{Chip, Live, RunCard, Stands, Step, marks::Mark};

/// A step as the card shows it.
pub(super) struct Row<'a> {
    pub mark: Mark,
    pub words: &'a str,
    /// What the run said last, under the stage of its plan that it is at.
    pub said: &'a str,
    /// What it does now, or what holds it up.
    pub now: &'a str,
    pub held: Option<&'a str>,
    pub chips: Vec<Chip<'a>>,
    /// The site its tab is on: the icon and the name.
    pub site: Option<(AnyElement, SharedString)>,
}

impl<'a> Row<'a> {
    fn new(mark: Mark, words: &'a str, chips: &[Chip<'a>]) -> Self {
        Self {
            mark,
            words,
            said: "",
            now: "",
            held: None,
            chips: chips.to_vec(),
            site: None,
        }
    }
}

/// How many steps the run has to show once it is over.
pub(super) fn count(run: &RunCard<'_>) -> usize {
    if run.stages.is_empty() {
        run.steps.len()
    } else {
        run.stages.len()
    }
}

/// All the steps of a run that stands so, and what of it is on.
pub(super) fn rows<'a>(run: &RunCard<'a>, stands: Stands, live: Option<Live<'a>>) -> Vec<Row<'a>> {
    let mut rows = if run.stages.is_empty() {
        told(&run.steps, stands)
    } else {
        planned(run, stands)
    };
    let Some(live) = live else {
        return rows;
    };
    let step = run.steps.last();
    let said = step.map_or("", |step| step.text);
    let chips = step.map_or(&[][..], |step| &step.chips);
    let now = run.now.unwrap_or_default();
    let stage = run
        .stages
        .iter()
        .position(|stage| stage.state == State::Now);
    let at = match stage {
        Some(at) => {
            rows[at].said = said;
            rows[at].now = now;
            rows[at].chips = chips.to_vec();
            at
        }
        // It is at no stage of a plan: what it said last is the step it is at, or what it does while it said nothing.
        None => {
            let (words, now) = if said.is_empty() {
                (now, "")
            } else {
                (said, now)
            };
            let mut row = Row::new(Mark::at(stands), words, chips);
            row.now = now;
            if run.stages.is_empty() {
                rows.pop();
            }
            let to_come = |row: &Row<'_>| row.mark == Mark::ToCome;
            let at = rows.iter().position(to_come).unwrap_or(rows.len());
            rows.insert(at, row);
            at
        }
    };
    rows[at].held = live.held;
    rows[at].site = live.site;
    rows
}

/// What the run said it does. It went on from each step but the last, which says how the run stands.
fn told<'a>(steps: &[Step<'a>], stands: Stands) -> Vec<Row<'a>> {
    let last = steps.len().saturating_sub(1);
    let mark = |at| {
        if at == last {
            Mark::at(stands)
        } else {
            Mark::Done
        }
    };
    let steps = steps.iter().enumerate();
    steps
        .map(|(at, step)| Row::new(mark(at), step.text, &step.chips))
        .collect()
}

fn planned<'a>(run: &RunCard<'a>, stands: Stands) -> Vec<Row<'a>> {
    let stages = run.stages.iter();
    stages
        .map(|stage| Row::new(Mark::of(stage, stands), &stage.title, &[]))
        .collect()
}
