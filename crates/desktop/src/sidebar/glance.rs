//! What the box that asks Sid from any app shows of the chat on screen, read only: where the
//! transcript was when a question was sent, and then what came of it (`app::ask_anywhere`).
//! Nothing here changes a run or the chat.

use super::{Entry, Sidebar};

/// What came of a question so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Glance {
    /// At work, with the last line of what it does, when it said one.
    Working(Option<String>),
    /// It waits for the person in the panel: a question, an approval, a pause or a model key.
    NeedsYou,
    /// Answered.
    Answered(String),
    /// Ended with nothing to show.
    Ended,
}

/// What the agent's button on the toolbar says of the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pulse {
    Idle,
    /// A run is on.
    Working,
    /// A run waits for the person.
    NeedsYou,
}

impl Sidebar {
    /// What the agent is doing, in the one word the toolbar's button gives it.
    pub(crate) fn pulse(&self) -> Pulse {
        match (
            self.has_run(),
            self.waiting || self.awaiting || !self.questions.is_empty(),
        ) {
            (false, _) => Pulse::Idle,
            (true, true) => Pulse::NeedsYou,
            (true, false) => Pulse::Working,
        }
    }

    /// What a run that is on says of itself in a line: what holds it up, or how long it has gone on.
    pub(crate) fn pulse_detail(&self) -> Option<String> {
        self.status.clone().or_else(|| self.count())
    }

    /// Where the chat on screen is now, for `glance` to read on from.
    pub(crate) fn mark(&self) -> usize {
        self.transcript.len()
    }

    /// What came of the question sent when the chat was at `mark`.
    pub(crate) fn glance(&self, mark: usize) -> Glance {
        let new = self.transcript.get(mark..).unwrap_or_default();
        let held = self.waiting || self.awaiting || !self.questions.is_empty();
        glance_of(new, self.has_run(), held)
    }
}

/// What the entries added since a question say of it, while a run is on (`running`) and while it
/// waits for the person (`held`).
fn glance_of(new: &[Entry], running: bool, held: bool) -> Glance {
    if running {
        if held {
            return Glance::NeedsYou;
        }
        let doing = new.iter().rev().find_map(|entry| match entry {
            Entry::Activity(text) | Entry::Note { text, .. } => Some(text.clone()),
            _ => None,
        });
        return Glance::Working(doing);
    }
    let reply = new.iter().rev().find_map(|entry| match entry {
        Entry::Reply(text) if !text.trim().is_empty() => Some(text.clone()),
        Entry::Draft(draft) if !draft.answer().trim().is_empty() => Some(draft.answer().to_owned()),
        _ => None,
    });
    match reply {
        Some(text) => Glance::Answered(text),
        None if new.iter().any(|entry| {
            matches!(
                entry,
                Entry::NeedsKey { .. } | Entry::Ask(_) | Entry::Fact(_)
            )
        }) =>
        {
            Glance::NeedsYou
        }
        None => Glance::Ended,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_is_working_then_answered_or_waits_for_the_person() {
        let asked = Entry::User("What is on this page?".into());
        let doing = Entry::Activity("Reading the page".into());
        assert_eq!(
            glance_of(&[asked.clone(), doing.clone()], true, false),
            Glance::Working(Some("Reading the page".into()))
        );
        assert_eq!(glance_of(&[asked.clone()], true, true), Glance::NeedsYou);
        let answered = [asked.clone(), doing, Entry::Reply("A recipe.".into())];
        assert_eq!(
            glance_of(&answered, false, false),
            Glance::Answered("A recipe.".into())
        );
        let no_key = [
            asked.clone(),
            Entry::NeedsKey {
                task: "What is on this page?".into(),
            },
        ];
        assert_eq!(glance_of(&no_key, false, false), Glance::NeedsYou);
        assert_eq!(glance_of(&[asked], false, false), Glance::Ended);
        assert_eq!(glance_of(&[], false, false), Glance::Ended);
    }
}
