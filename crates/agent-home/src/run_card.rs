//! The card of a run in the panel's chat (docs/agent-sidebar.md), in place of the lines the run told: what it is about,
//! how it stands, the steps it took with the one it is at, and what the person can do with it. The panel gives it the
//! run as `blocks` grouped it out of the record, the words in the person's language, and what a press does. What the
//! card shows, and when, is decided here.

mod cut;
mod group;
mod marks;
mod parts;
mod steps;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use design_tokens::{Tokens, run, shadow};
use gpui::{AnyElement, ClickEvent, Context, Div, SharedString, Window, div, prelude::*, px};
use sid_harness::mission::How;

pub use group::{Block, Chip, End, Line, On, RunCard, Step, blocks};

use crate::named::Named as _;

/// How a run stands: the edge of its card, the dot before its title and its status say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    Working,
    /// It asks something of the person.
    Answer,
    /// It asks the person's leave.
    Leave,
    /// It needs the person's hand on the page.
    Hand,
    /// The person has its tab.
    Taken,
    Done,
    Stopped,
    Failed,
    /// It is over, and how it ended was not kept.
    Over,
}

impl Stands {
    /// How a run that is over stands.
    fn over(end: Option<End>) -> Self {
        match end.and_then(|end| end.how) {
            Some(How::Done) => Self::Done,
            Some(How::Failed) => Self::Failed,
            Some(How::Stopped) => Self::Stopped,
            None => Self::Over,
        }
    }
}

/// What the person can do with a run that is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    TakeOver,
    GiveBack,
    Continue,
    Stop,
    /// Brings the run's tab to the front.
    ShowTab,
    /// Watches it in Full Agent.
    Watch,
}

/// A part of the card that is folded, or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fold {
    Steps,
    /// Steps from before those shown.
    MoreSteps,
    /// Every line of the run, as the record has them.
    Record,
    /// Lines from before those shown.
    MoreLines,
}

/// A press on the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Act(Act),
    Fold(Fold),
}

/// How many steps a run at work shows before the one it is at.
const LAST: usize = 3;
/// How many more steps or lines a press shows.
const PAGE: usize = 50;

/// How much of a run the person opened, which the panel keeps for each run of its chat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Open {
    steps: usize,
    lines: usize,
}

impl Open {
    /// What a press on a fold makes of it.
    pub fn press(&mut self, fold: Fold) {
        let turned = |shown: usize| if shown == 0 { PAGE } else { 0 };
        match fold {
            Fold::Steps => self.steps = turned(self.steps),
            Fold::MoreSteps => self.steps += PAGE,
            Fold::Record => self.lines = turned(self.lines),
            Fold::MoreLines => self.lines += PAGE,
        }
    }

    /// Whether the card is open at all: its title is whole then, and what the run understood stands under it.
    fn is_open(self) -> bool {
        self != Self::default()
    }
}

/// What the card says in the person's language. The run's own words are in the language it told them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Says<'a> {
    Stands(Stands),
    /// At work at this stage of its plan, of so many.
    Stage(usize, usize),
    Act(Act),
    ShowSteps(usize),
    HideSteps,
    EarlierSteps(usize),
    ShowRecord,
    HideRecord,
    EarlierLines(usize),
    /// Something the run used, which failed.
    Failed(&'a str),
    /// What the person said to the run meanwhile.
    You(&'a str),
}

/// A run for its card.
pub struct Card<'a> {
    /// Tells this card's elements apart from every other's.
    pub key: usize,
    pub run: &'a RunCard<'a>,
    pub open: Open,
    /// What the panel knows of the run while it is on; none once it is over.
    pub live: Option<Live<'a>>,
    /// The row of how long it took and what it cost, once that is known.
    pub took: Option<AnyElement>,
    pub dark: bool,
}

/// A run that is on.
pub struct Live<'a> {
    pub stands: Stands,
    /// What holds it up, in the person's language.
    pub held: Option<&'a str>,
    /// The site its tab is on: the icon and the name.
    pub site: Option<(AnyElement, SharedString)>,
    /// Whether the person may take its tab over.
    pub can_take_over: bool,
    /// Whether its tab is not the one in front.
    pub behind: bool,
}

/// How the panel draws what the card holds.
pub struct Draw<'a> {
    /// Words of the run, which can be selected with the rest of the chat. They are asked for in the order they stand.
    pub words: &'a dyn Fn(&str) -> Div,
    /// An entry of the record, as the chat draws one that stands by itself.
    pub entry: &'a dyn Fn(usize) -> AnyElement,
    pub say: &'a dyn Fn(Says<'_>) -> String,
}

/// The card. A press on it goes to `press`.
pub fn run_card<V: 'static>(
    card: Card<'_>,
    draw: &Draw<'_>,
    cx: &Context<V>,
    press: impl Fn(&mut V, Press, &mut Window, &mut Context<V>) + 'static,
) -> Div {
    let Card {
        key,
        run,
        open,
        live,
        took,
        dark,
    } = card;
    let press = Rc::new(press);
    let pressed = |what: Press| {
        let press = press.clone();
        cx.listener(move |view, _: &ClickEvent, window, cx| press(view, what, window, cx))
    };
    let act = |act: Act| {
        let main = matches!(act, Act::Continue | Act::GiveBack);
        let words = (draw.say)(Says::Act(act));
        parts::button(format!("run-{key}-{act:?}"), words, main, dark)
            .on_click(pressed(Press::Act(act)))
    };
    let fold = |fold: Fold, says: Says<'_>, up: bool| {
        parts::fold(format!("run-{key}-{fold:?}"), (draw.say)(says), up, dark)
            .on_click(pressed(Press::Fold(fold)))
    };

    let on = live.is_some();
    let stands = match &live {
        Some(live) => live.stands,
        None => Stands::over(run.end),
    };
    let own = run::Colors::of(dark);
    let edge = match stands {
        Stands::Working => own.edge_working,
        Stands::Answer | Stands::Leave | Stands::Hand => own.edge_waiting,
        Stands::Failed => own.edge_failed,
        Stands::Taken | Stands::Done | Stands::Stopped | Stands::Over => own.edge,
    };
    let acts = live.as_ref().map(acts).unwrap_or_default();
    let head = parts::head(key, run, stands, open.is_open(), draw, dark);

    // At work it shows the step it is at and the last before it, and once it is over those the person opened. The
    // stages of a plan are few: they are all there or none.
    let count = steps::count(run);
    let shown = if on {
        LAST + 1 + open.steps
    } else {
        open.steps
    };
    let rows = if shown > 0 {
        steps::rows(run, stands, live)
    } else {
        Vec::new()
    };
    let earlier = if run.stages.is_empty() {
        rows.len().saturating_sub(shown)
    } else {
        0
    };
    let steps = (!rows.is_empty()).then(|| {
        let last = rows.len() - 1;
        let rows = rows.into_iter().enumerate().skip(earlier);
        div()
            .flex()
            .flex_col()
            .gap(run::STEP_GAP)
            .when(earlier > 0, |steps| {
                let says = Says::EarlierSteps(earlier);
                steps.child(parts::folds().child(fold(Fold::MoreSteps, says, true)))
            })
            .children(rows.map(|(at, row)| {
                parts::row(row, open.is_open() || at == last, draw, dark)
                    .named(move || format!("run-{key}-step-{at}"))
            }))
    });

    let steps_fold = if count == 0 {
        None
    } else if open.steps > 0 {
        Some(fold(Fold::Steps, Says::HideSteps, true))
    } else {
        (!on).then(|| fold(Fold::Steps, Says::ShowSteps(count), false))
    };
    // The record is a step further than the steps: a run that is over offers it once those are open, or are none.
    let lines = open.lines.min(run.record.len());
    let record_fold = if lines > 0 {
        Some(fold(Fold::Record, Says::HideRecord, true))
    } else {
        (on || open.steps > 0 || count == 0).then(|| fold(Fold::Record, Says::ShowRecord, false))
    };
    let folds = parts::folds().children(steps_fold).children(record_fold);
    let record = (lines > 0).then(|| {
        let earlier = run.record.len() - lines;
        div()
            .named(move || format!("run-{key}-record"))
            .flex()
            .flex_col()
            .gap(px(8.))
            .pt(run::GAP)
            .border_t_1()
            .border_color(Tokens::of(dark).hairline)
            .when(earlier > 0, |record| {
                let says = Says::EarlierLines(earlier);
                record.child(parts::folds().child(fold(Fold::MoreLines, says, true)))
            })
            .children(run.record[earlier..].iter().map(|at| (draw.entry)(*at)))
    });
    // The record ends with the row of how long the run took.
    let took = took
        .filter(|_| lines == 0)
        .map(|took| div().named(move || format!("run-{key}-took")).child(took));

    div()
        .named(move || format!("run-{key}"))
        .flex()
        .flex_col()
        .gap(run::GAP)
        .p(run::PAD)
        .rounded(run::RADIUS)
        .bg(Tokens::of(dark).card)
        .shadow(shadow(edge))
        .child(head)
        .when(!run.stages.is_empty(), |card| {
            card.child(marks::bar(run.stages, stands, dark))
        })
        .children(steps)
        .child(folds)
        .children(record)
        .children(took)
        .when(!acts.is_empty(), |card| {
            card.child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(run::BUTTON_GAP)
                    .children(acts.into_iter().map(act)),
            )
        })
}

/// The buttons of a run that is on, in their order.
fn acts(live: &Live<'_>) -> Vec<Act> {
    let first = match live.stands {
        Stands::Taken => Some(Act::GiveBack),
        Stands::Hand => Some(Act::Continue),
        _ => live.can_take_over.then_some(Act::TakeOver),
    };
    let mut acts: Vec<Act> = first.into_iter().collect();
    acts.push(Act::Stop);
    if live.behind {
        acts.push(Act::ShowTab);
    }
    if live.stands == Stands::Working {
        acts.push(Act::Watch);
    }
    acts
}
