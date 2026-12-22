//! What the box that asks Sid from any app shows of the chat on screen, read only: where the
//! transcript was when a question was sent, and then what came of it (`app::ask_anywhere`).
//! Nothing here changes a run or the chat.

use super::{Entry, Sidebar, timer::Count};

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

/// What the agent's chip in the address, and its card at the foot of the sidebar, say of the agent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pulse {
    Idle,
    /// A run is on.
    Working,
    /// A run waits for the person.
    NeedsYou,
    /// The person took the run's tab over, and the run waits until they give it back.
    Paused,
    /// The last run ended on a failure, and nothing has run since.
    Stuck,
}

impl Pulse {
    /// The one word the chip gives the state.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Idle => "Idle",
            Self::Working => "Working",
            Self::NeedsYou => "Needs you",
            Self::Paused => "Paused",
            Self::Stuck => "Stuck",
        }
    }
}

impl Sidebar {
    /// What the agent is doing, read from the mission of the chat on screen and the run going on.
    pub(crate) fn pulse(&self) -> Pulse {
        let mission = self.missions.snapshot(&self.mission);
        let failed = mission
            .and_then(|mission| mission.ended.as_ref())
            .is_some_and(|ending| ending.how == sid_harness::mission::How::Failed);
        pulse_of(
            self.has_run(),
            self.waiting || self.awaiting || !self.questions.is_empty(),
            mission.is_some_and(|mission| mission.taken),
            failed,
        )
    }

    /// How the last run of the chat on screen ended, in its own words, when it failed.
    pub(crate) fn failure(&self) -> Option<String> {
        let ending = self.missions.snapshot(&self.mission)?.ended.as_ref()?;
        (ending.how == sid_harness::mission::How::Failed && !ending.text.trim().is_empty())
            .then(|| ending.text.clone())
    }

    /// What a run that is on says of itself in a line: what holds it up, or how long it has gone on and what it has
    /// cost.
    pub(crate) fn pulse_detail(&self) -> Option<String> {
        let count = || self.count().map(Count::words);
        self.status.clone().or_else(count)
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

/// The agent's state from whether a run goes on, whether it waits for the person (`held`), whether
/// the person holds its tab (`taken`) and whether the last run failed. A tab the person took over
/// is paused whatever the run does meanwhile; a failure shows only until another run begins.
fn pulse_of(running: bool, held: bool, taken: bool, failed: bool) -> Pulse {
    match (running, held) {
        _ if taken => Pulse::Paused,
        (true, true) => Pulse::NeedsYou,
        (true, false) => Pulse::Working,
        (false, _) if failed => Pulse::Stuck,
        (false, _) => Pulse::Idle,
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
            Entry::Note { text, .. } => Some(text.clone()),
            entry => entry.line().map(str::to_owned),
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

    #[test]
    fn what_a_run_does_now_is_the_last_line_or_note_it_left() {
        let note = Entry::Note {
            text: "Compare desk lamps".into(),
            detail: "Starting at https://lamps.example/".into(),
        };
        let doing = Entry::Activity("Opening a page".into());
        let now = |new: &[Entry]| glance_of(new, true, false);
        let says = |text: &str| Glance::Working(Some(text.into()));
        assert_eq!(now(&[]), Glance::Working(None));
        assert_eq!(
            now(&[doing.clone(), note.clone()]),
            says("Compare desk lamps")
        );
        // What the person says to the run, an answer and its pages are not what it does.
        let said = Entry::User("The brass one".into());
        let pages = Entry::Sources(Vec::new());
        let answer = Entry::Reply("Sign in on the page.".into());
        assert_eq!(
            now(&[note, doing, said, answer, pages]),
            says("Opening a page")
        );
    }

    #[test]
    fn a_line_a_run_told_is_what_it_does_now_as_one_of_the_window_s_own() {
        let told = Entry::Worked {
            text: "Scrolling".into(),
            kind: super::super::entry::Work::Did,
        };
        let window = Entry::Activity("Opening a page".into());
        let doing = |new: &[Entry]| glance_of(new, true, false);
        let says = |text: &str| Glance::Working(Some(text.into()));
        assert_eq!(doing(&[window.clone(), told.clone()]), says("Scrolling"));
        assert_eq!(doing(&[told, window]), says("Opening a page"));
    }

    #[test]
    fn the_chip_says_what_the_agent_does_and_a_taken_tab_is_paused_first() {
        assert_eq!(pulse_of(false, false, false, false), Pulse::Idle);
        assert_eq!(pulse_of(true, false, false, false), Pulse::Working);
        assert_eq!(pulse_of(true, true, false, false), Pulse::NeedsYou);
        // The person holds the run's tab: paused, whether the run waits meanwhile or not.
        assert_eq!(pulse_of(true, false, true, false), Pulse::Paused);
        assert_eq!(pulse_of(true, true, true, false), Pulse::Paused);
        // A failed run shows until another begins.
        assert_eq!(pulse_of(false, false, false, true), Pulse::Stuck);
        assert_eq!(pulse_of(true, false, false, true), Pulse::Working);
        assert_eq!(
            [
                Pulse::Idle,
                Pulse::Working,
                Pulse::NeedsYou,
                Pulse::Paused,
                Pulse::Stuck
            ]
            .map(Pulse::word),
            ["Idle", "Working", "Needs you", "Paused", "Stuck"]
        );
    }
}
