//! The record of a chat, grouped for the screen (docs/agent-sidebar.md): what a run told is one card after its request,
//! and everything else is drawn by itself. The record is given as it is, one `Line` for each entry, and is neither
//! changed nor copied: what comes out names its entries by their place, each of them once.

use std::ops::Range;

use sid_harness::{
    mission::{How, board::Stage},
    resource::ResourceKind,
};

#[cfg(test)]
mod tests;

/// An entry of the record, as far as a card goes by it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Line<'a> {
    /// What the person said.
    Person(&'a str),
    /// What the person asked that no run does: it waits for a key, or is about words they picked.
    Aside,
    /// One of the window's own first lines of a run.
    Start(&'a str),
    /// What the run says it does, in its own words.
    Said(&'a str),
    /// What it did on the page.
    Did(&'a str),
    /// Where it is or what held it up, in words that are the same in every run.
    State(&'a str),
    /// Something it used.
    Used {
        kind: ResourceKind,
        title: &'a str,
        failed: bool,
    },
    /// What it understood of the request, empty when it did not say, with where it starts and when it is done.
    Understood { text: &'a str, detail: &'a str },
    /// A line of the window's own, or any line of a chat kept before lines had a kind.
    Plain(&'a str),
    /// What Sid told the person: the answer, or why the run stops for them.
    Reply(&'a str),
    /// An answer a search drafted, which can become the answer.
    Draft,
    /// Drawn by itself wherever it is: the pages of an answer, a card, a picture.
    Other,
    /// The run ended, with the stages of its plan as they stood then.
    Ended {
        how: How,
        millis: u64,
        cost: f64,
        stages: &'a [Stage],
    },
}

/// The run that is on, as far as the record does not say it.
#[derive(Clone, Copy, Debug)]
pub struct On<'a> {
    /// The stages of its plan, as last told.
    pub stages: &'a [Stage],
    /// It waits for the person: it has a card, however little it told so far.
    pub waits: bool,
}

/// What the screen shows of the record, one after the other.
#[derive(Clone, Debug, PartialEq)]
pub enum Block<'a> {
    /// The entry at this place, by itself.
    Entry(usize),
    Run(RunCard<'a>),
    /// A run that told nothing yet but where it is, or answered with nothing else: a row while it is on, and nothing
    /// after.
    Quiet {
        on: bool,
        now: Option<&'a str>,
        /// Its entries, which nothing shows any more.
        lines: Vec<usize>,
    },
}

/// A run, as its card shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct RunCard<'a> {
    /// Where its request is in the record: what the view knows the card by.
    pub request: usize,
    /// What the run understood of the request, else the first line of the request.
    pub title: &'a str,
    /// Where it starts and when it is done; empty when the run did not say.
    pub detail: &'a str,
    pub steps: Vec<Step<'a>>,
    /// What it does now, under its last step.
    pub now: Option<&'a str>,
    /// The stages of its plan, which stand in place of the steps; none for a run without a plan.
    pub stages: &'a [Stage],
    /// Every entry the card stands for, in the order of the record.
    pub record: Vec<usize>,
    /// None while the run is on.
    pub end: Option<End>,
}

/// What a run said it does, with what came under it.
#[derive(Clone, Debug, PartialEq)]
pub struct Step<'a> {
    /// Empty for what came before the run's first words.
    pub text: &'a str,
    pub chips: Vec<Chip<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Chip<'a> {
    /// Something the run used, once however often it did, with how that went last.
    Used {
        kind: ResourceKind,
        title: &'a str,
        failed: bool,
    },
    /// What the person said to the run meanwhile.
    Said(&'a str),
}

/// How a run ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    /// None for a run of a chat kept before this was.
    pub how: Option<How>,
    /// How long it took, in milliseconds, and what it cost, in dollars.
    pub took: Option<(u64, f64)>,
}

/// The record as the screen shows it. `on`: a run is on, which is the last one of the record.
pub fn blocks<'a>(lines: &[Line<'a>], on: Option<On<'a>>) -> Vec<Block<'a>> {
    let mut blocks = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        if let Some(request) = begins(lines, at) {
            let (end, open) = extent(lines, at);
            // A run with no end that is not on was cut off, or is older than its end is kept.
            let on = on.filter(|_| open && end == lines.len());
            let end = if open && on.is_none() {
                last_word(lines, at..end)
            } else {
                end
            };
            group(request, lines, at..end, on, &mut blocks);
            at = end;
        } else {
            blocks.push(Block::Entry(at));
            at += 1;
        }
    }
    blocks
}

/// A run begins at what the person said, its request, when the window's own first lines come right after it.
fn begins<'a>(lines: &[Line<'a>], at: usize) -> Option<&'a str> {
    match lines[at..] {
        [Line::Person(request), Line::Start(_), ..] => Some(request),
        _ => None,
    }
}

/// Where the run that begins at `at` is over, and whether its end is missing: it goes to the line that ends it, else to
/// where something else begins.
fn extent(lines: &[Line<'_>], at: usize) -> (usize, bool) {
    for next in at + 1..lines.len() {
        match lines[next] {
            Line::Ended { .. } => return (next + 1, false),
            Line::Aside => return (next, true),
            _ if begins(lines, next).is_some() => return (next, true),
            _ => {}
        }
    }
    (lines.len(), true)
}

/// The place after the last entry that is surely of a run whose end is missing: the window's own words after its answer
/// are not.
fn last_word(lines: &[Line<'_>], run: Range<usize>) -> usize {
    let last = run.clone().rev().find(|at| {
        !matches!(
            lines[*at],
            Line::Person(_) | Line::Start(_) | Line::Plain(_) | Line::Draft | Line::Other
        )
    });
    last.map_or(run.end, |last| last + 1)
}

/// Whether the entry is what the person said right before Sid told them something, or what Sid told them then: the two
/// stay together, by themselves.
fn exchange(lines: &[Line<'_>], at: usize) -> bool {
    let pair = |at: usize| matches!(lines[at..], [Line::Person(_), Line::Reply(_), ..]);
    pair(at) || at.checked_sub(1).is_some_and(pair)
}

/// The run of the entries `run`: its request, its card, then what is drawn by itself, in their order.
fn group<'a>(
    request: &'a str,
    lines: &[Line<'a>],
    run: Range<usize>,
    on: Option<On<'a>>,
    blocks: &mut Vec<Block<'a>>,
) {
    let answer = answer(lines, run.clone(), on.is_some());
    let own = |at: usize| {
        matches!(lines[at], Line::Draft | Line::Other) || Some(at) == answer || exchange(lines, at)
    };
    let told = run.start + 1..run.end;
    let has_card = on.is_some_and(|on| on.waits)
        || told.clone().any(|at| {
            !own(at)
                && !matches!(
                    lines[at],
                    Line::Start(_) | Line::State(_) | Line::Ended { .. }
                )
        });
    blocks.push(Block::Entry(run.start));
    let place = blocks.len();
    let mut card = Building::new(run.start, request);
    for at in told {
        if own(at) || (!has_card && matches!(lines[at], Line::Ended { .. })) {
            blocks.push(Block::Entry(at));
        } else {
            card.take(at, lines[at]);
        }
    }
    let mut card = card.card;
    match on {
        Some(on) => card.stages = on.stages,
        None => {
            card.now = None;
            // Sid was closed in the middle of a run that has neither its end nor an answer.
            card.end.get_or_insert(End {
                how: answer.is_none().then_some(How::Stopped),
                took: None,
            });
        }
    }
    let block = if has_card {
        Block::Run(card)
    } else {
        Block::Quiet {
            on: on.is_some(),
            now: card.now,
            lines: card.record,
        }
    };
    blocks.insert(place, block);
}

/// The entry that is the run's answer: what Sid told the person last, when nothing of the run comes after it. An answer
/// that repeats the run's last line is not told again, so that line is it. A run that is on has none yet: what it told
/// is why it stops for the person.
fn answer(lines: &[Line<'_>], run: Range<usize>, on: bool) -> Option<usize> {
    if on {
        return None;
    }
    let told = run.start + 1..run.end;
    let drafted = lines[told.clone()].contains(&Line::Draft);
    let ended = |how: &How| *how != How::Stopped;
    let said = lines[told.clone()]
        .iter()
        .any(|line| matches!(line, Line::Ended { how, .. } if ended(how)));
    let last = told
        .rev()
        .find(|at| !matches!(lines[*at], Line::Ended { .. } | Line::Draft | Line::Other))?;
    match lines[last] {
        Line::Reply(_) => Some(last),
        Line::Said(_) | Line::Did(_) | Line::State(_) | Line::Plain(_) if said && !drafted => {
            Some(last)
        }
        _ => None,
    }
}

/// A card while its entries are read.
struct Building<'a> {
    card: RunCard<'a>,
    /// What was used so far, with the step and the chip of it.
    used: Vec<(ResourceKind, &'a str, usize, usize)>,
}

impl<'a> Building<'a> {
    fn new(at: usize, request: &'a str) -> Self {
        let first = request.lines().find(|line| !line.trim().is_empty());
        Self {
            card: RunCard {
                request: at,
                title: first.unwrap_or(request).trim(),
                detail: "",
                steps: Vec::new(),
                now: None,
                stages: &[],
                record: Vec::new(),
                end: None,
            },
            used: Vec::new(),
        }
    }

    fn take(&mut self, at: usize, line: Line<'a>) {
        self.card.record.push(at);
        match line {
            Line::Said(text) | Line::Reply(text) => self.step(text),
            Line::Understood { text, detail } if self.card.detail.is_empty() => {
                if !text.is_empty() {
                    self.card.title = text;
                }
                self.card.detail = detail;
            }
            Line::Start(text)
            | Line::Did(text)
            | Line::State(text)
            | Line::Plain(text)
            | Line::Understood { text, .. } => {
                let said = self.card.steps.last().is_some_and(|step| step.text == text);
                self.card.now = (!said).then_some(text);
            }
            Line::Person(text) => {
                self.chip(Chip::Said(text));
            }
            Line::Used {
                kind,
                title,
                failed,
            } => self.used(kind, title, failed),
            Line::Ended {
                how,
                millis,
                cost,
                stages,
            } => {
                self.card.stages = stages;
                self.card.end = Some(End {
                    how: Some(how),
                    took: Some((millis, cost)),
                });
            }
            Line::Aside | Line::Draft | Line::Other => {}
        }
    }

    /// The run says what it does. The same words again are the same step, which goes on.
    fn step(&mut self, text: &'a str) {
        match self.card.steps.last_mut() {
            Some(last) if last.text == text => return,
            Some(last) if last.text.is_empty() => last.text = text,
            _ => self.card.steps.push(Step {
                text,
                chips: Vec::new(),
            }),
        }
        self.card.now = None;
    }

    /// Puts a chip under the step the run is at, and says where it is.
    fn chip(&mut self, chip: Chip<'a>) -> (usize, usize) {
        let steps = &mut self.card.steps;
        if steps.is_empty() {
            steps.push(Step {
                text: "",
                chips: Vec::new(),
            });
        }
        let step = steps.len() - 1;
        steps[step].chips.push(chip);
        (step, steps[step].chips.len() - 1)
    }

    fn used(&mut self, kind: ResourceKind, title: &'a str, failed: bool) {
        let known = self
            .used
            .iter()
            .find(|used| (used.0, used.1) == (kind, title));
        let chip = Chip::Used {
            kind,
            title,
            failed,
        };
        match known {
            Some(&(.., step, at)) => self.card.steps[step].chips[at] = chip,
            None => {
                let (step, at) = self.chip(chip);
                self.used.push((kind, title, step, at));
            }
        }
    }
}
