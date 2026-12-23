//! The record as the card of a run reads it (docs/agent-sidebar.md): what each entry is to it. A line kept before lines
//! had a kind is known by the window's own words, which are the same in every run.

use std::sync::LazyLock;

use agent_home::run_card::Line;
use sid_harness::{mission, resource::ResourceStatus};

use super::super::{
    Entry,
    entry::{STATES, Work},
    timer,
};
use crate::locale::in_each;

/// Each entry of the record as a line, in their order.
pub(super) fn lines(record: &[Entry]) -> Vec<Line<'_>> {
    let next = record.iter().skip(1).map(Some).chain([None]);
    let pairs = record.iter().zip(next);
    pairs.map(|(entry, next)| line(entry, next)).collect()
}

fn line<'a>(entry: &'a Entry, next: Option<&Entry>) -> Line<'a> {
    match entry {
        Entry::User(_) if next.is_some_and(of_no_run) => Line::Aside,
        Entry::User(text) => Line::Person(text),
        Entry::Worked { text, kind } => match kind {
            Work::Start => Line::Start(text),
            Work::Said => Line::Said(text),
            Work::Did => Line::Did(text),
            Work::State => Line::State(text),
            Work::Used {
                resource,
                title,
                status,
            } => Line::Used {
                kind: *resource,
                title,
                failed: *status == ResourceStatus::Failed,
            },
        },
        Entry::Activity(text) if BEGINNINGS.have(text) => Line::Start(text),
        Entry::Activity(text) if SAME.have(text) => Line::State(text),
        Entry::Activity(text) => Line::Plain(text),
        Entry::Note { text, detail } if detail.lines().any(|line| GOALS.have(line)) => {
            Line::Understood {
                text: if NO_SUMMARY.have(text) { "" } else { text },
                detail,
            }
        }
        Entry::Note { text, .. } => Line::State(text),
        // No answer: the person stopped the run, which its card says.
        Entry::Reply(text) if STOPPED.have(text) => Line::State(text),
        Entry::Reply(text) => Line::Reply(text),
        Entry::Draft(_) => Line::Draft,
        Entry::Took {
            millis,
            how,
            cost,
            stages,
        } => Line::Ended {
            how: match how {
                timer::How::Done => mission::How::Done,
                timer::How::Failed => mission::How::Failed,
                timer::How::Stopped => mission::How::Stopped,
            },
            millis: *millis,
            cost: *cost,
            stages,
        },
        Entry::Picture(_)
        | Entry::Given { .. }
        | Entry::File(_)
        | Entry::NeedsKey { .. }
        | Entry::Ask(_)
        | Entry::Offer(_)
        | Entry::Fact(_)
        | Entry::Crew { .. }
        | Entry::Remembered(_)
        | Entry::Sources(_) => Line::Other,
    }
}

/// Whether what the person said right before this entry is for no run: it waits for a model key, or is about words they
/// picked on the page.
fn of_no_run(next: &Entry) -> bool {
    matches!(next, Entry::NeedsKey { .. }) || next.line().is_some_and(|text| PICKED.have(text))
}

/// The first lines of a run (`submit.rs`).
static BEGINNINGS: LazyLock<Known> = LazyLock::new(|| {
    Known::new(&[
        "Looking at the current tab",
        "Reading {} tab given as reference",
        "Reading {} tabs given as reference",
    ])
});
/// The lines of its progress that every run tells alike.
static SAME: LazyLock<Known> = LazyLock::new(|| Known::new(&STATES));
/// What stands under what a run understood of its request, and that when it did not say what (the harness's
/// `conduct/steps.rs`).
static GOALS: LazyLock<Known> = LazyLock::new(|| Known::new(&["Starting at {}", "Done when {}"]));
static NO_SUMMARY: LazyLock<Known> = LazyLock::new(|| Known::new(&["Understood."]));
/// What the chat says when the person stops a run.
static STOPPED: LazyLock<Known> = LazyLock::new(|| Known::new(&["Stopped."]));
/// The line of a question about words the person picked (`selection.rs`).
static PICKED: LazyLock<Known> = LazyLock::new(|| Known::new(&["Reading your selection"]));

/// Texts of Sid's own, as its screens have them in each language: what comes before the part that differs, and after it
/// when there is one.
struct Known(Vec<(&'static str, Option<&'static str>)>);

impl Known {
    fn new(texts: &[&'static str]) -> Self {
        let texts = texts.iter().flat_map(|english| in_each(english));
        let parted = |text: &'static str| match text.split_once("{}") {
            Some((before, after)) => (before, Some(after)),
            None => (text, None),
        };
        Self(texts.map(parted).collect())
    }

    fn have(&self, text: &str) -> bool {
        self.0.iter().any(|(before, after)| match after {
            Some(after) => text
                .strip_prefix(before)
                .is_some_and(|rest| rest.ends_with(after)),
            None => text == *before,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_a_line_is_known_by_has_its_korean() {
        let known = [&BEGINNINGS, &SAME, &GOALS, &NO_SUMMARY, &STOPPED, &PICKED];
        for known in known {
            for pair in known.0.chunks(2) {
                assert_ne!(pair[0], pair[1]);
            }
        }
    }

    #[test]
    fn a_text_with_something_in_it_is_known_by_what_is_round_it() {
        assert!(BEGINNINGS.have("Reading 12 tabs given as reference"));
        assert!(BEGINNINGS.have("참고용으로 받은 탭 2개를 읽는 중"));
        // The two ends do not share a letter, and nothing stands before or after them.
        assert!(!BEGINNINGS.have("Reading tabs given as reference"));
        assert!(!BEGINNINGS.have("Reading 2 tabs given as reference again"));
        assert!(!BEGINNINGS.have("Looking at the current tab again"));
        assert!(!GOALS.have("It is done when one is found"));
    }
}
