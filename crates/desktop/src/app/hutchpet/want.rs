//! What the agent calls for, read from the missions of every browser window through the harness's board: the
//! agent's own line across them (`board::voice`) and the cards of the missions. Only words and pictures are
//! chosen here (which clip shows a mood); the moods themselves are the harness's.

use std::collections::HashSet;

use browser_core::PetCharacter;
use gpui::App;
use hutchpet::Want;
use sid_harness::mission::{
    MissionSnapshot, RunState,
    board::{self, Mood, Standing},
};

use super::Reading;
use crate::window::BrowserWindow;

/// A run that ended done or failed this recently still gets its reaction.
const FRESH_MS: u64 = 30_000;

/// What the browser windows say now, the frontmost first.
pub(super) fn read(cx: &App) -> Reading {
    let stack = cx.window_stack().unwrap_or_else(|| cx.windows());
    let mut seen = HashSet::new();
    let browsers = stack
        .into_iter()
        .chain(cx.windows())
        .filter(|window| seen.insert(window.window_id()))
        .filter_map(|window| window.downcast::<BrowserWindow>())
        .filter_map(|handle| Some((handle, handle.read(cx).ok()?)))
        .filter(|(_, view)| view.uses_ai())
        .collect::<Vec<_>>();
    let Some((_, front)) = browsers.first() else {
        return Reading {
            shown: false,
            character: PetCharacter::default(),
            size: Default::default(),
            want: Want::Idle,
            target: None,
        };
    };
    let preferences = front.profile.preferences.hutchpet;
    // Ids are a window's own, so each is told apart by its window.
    let keys: Vec<String> = browsers
        .iter()
        .flat_map(|(handle, view)| {
            let window = handle.window_id().as_u64();
            view.sidebar
                .missions()
                .map(move |(id, _)| format!("{window}/{id}"))
        })
        .collect();
    let snapshots: Vec<_> = browsers
        .iter()
        .flat_map(|(handle, view)| {
            view.sidebar
                .missions()
                .map(move |(_, mission)| (*handle, mission))
        })
        .collect();
    let missions: Vec<(&str, &MissionSnapshot)> = keys
        .iter()
        .zip(&snapshots)
        .map(|(key, (_, mission))| (key.as_str(), *mission))
        .collect();
    let (want, about) = want_of(&missions, now_ms());
    let target = about
        .and_then(|key| keys.iter().position(|each| each == key))
        .map(|at| snapshots[at].0)
        .or_else(|| browsers.first().map(|(handle, _)| *handle));
    Reading {
        shown: preferences.shown,
        character: preferences.character,
        size: preferences.size,
        want,
        target,
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

/// What `missions` call for at `now_ms`, and the mission it is about (by its key), if one.
pub(super) fn want_of<'a>(
    missions: &[(&'a str, &'a MissionSnapshot)],
    now_ms: u64,
) -> (Want, Option<&'a str>) {
    let voice = board::voice(missions.iter().copied());
    let about = voice
        .mission
        .as_deref()
        .and_then(|id| missions.iter().find(|(key, _)| *key == id))
        .copied();
    let want = match voice.mood {
        Mood::NeedsYou => match about {
            Some((_, mission)) if matches!(mission.run, RunState::Handoff { .. }) => Want::Handoff,
            _ => Want::NeedsYou,
        },
        Mood::Waiting => Want::Taken,
        Mood::Working => match about {
            // Held up: the model is slow to answer.
            Some((_, mission)) if mission.status.is_some() => Want::Thinking,
            // Begun, with nothing said of what it does yet: it reads the page.
            _ if voice.step.is_empty() => Want::Looking,
            _ => Want::Working,
        },
        Mood::Idle => {
            let last = missions
                .iter()
                .max_by_key(|(_, mission)| mission.updated_ms);
            let fresh =
                last.filter(|(_, mission)| now_ms.saturating_sub(mission.updated_ms) < FRESH_MS);
            return match fresh.map(|(key, mission)| (*key, board::card(mission).standing)) {
                Some((key, Standing::Done)) => (Want::Done, Some(key)),
                Some((key, Standing::Failed)) => (Want::Failed, Some(key)),
                _ => (Want::Idle, None),
            };
        }
    };
    (want, about.map(|(key, _)| key))
}

#[cfg(test)]
mod tests {
    use sid_harness::mission::{Ending, Fact, How};

    use super::*;

    fn mission(run: RunState, updated_ms: u64) -> MissionSnapshot {
        MissionSnapshot {
            run,
            updated_ms,
            ..Default::default()
        }
    }

    #[test]
    fn nothing_running_is_idle_and_a_run_that_just_ended_gets_its_reaction() {
        assert_eq!(want_of(&[], 1_000), (Want::Idle, None));
        let mut done = mission(RunState::Idle, 1_000);
        done.ended = Some(Ending {
            how: How::Done,
            text: String::new(),
        });
        assert_eq!(want_of(&[("a", &done)], 2_000), (Want::Done, Some("a")));
        assert_eq!(
            want_of(&[("a", &done)], 1_000 + FRESH_MS),
            (Want::Idle, None)
        );
        let mut failed = mission(RunState::Idle, 1_000);
        failed.ended = Some(Ending {
            how: How::Failed,
            text: String::new(),
        });
        assert_eq!(want_of(&[("a", &failed)], 2_000).0, Want::Failed);
        let mut stopped = mission(RunState::Idle, 1_000);
        stopped.ended = Some(Ending {
            how: How::Stopped,
            text: String::new(),
        });
        assert_eq!(want_of(&[("a", &stopped)], 2_000).0, Want::Idle);
    }

    #[test]
    fn a_run_at_work_looks_first_then_works_and_thinks_while_the_model_is_slow() {
        let begun = mission(RunState::Working, 1_000);
        assert_eq!(want_of(&[("a", &begun)], 1_500), (Want::Looking, Some("a")));
        let mut slow = mission(RunState::Working, 1_000);
        slow.status = Some("Waiting for the model".into());
        assert_eq!(want_of(&[("a", &slow)], 1_500).0, Want::Thinking);
    }

    #[test]
    fn waiting_on_the_person_comes_first_and_a_handoff_is_told_apart_from_a_question() {
        let working = mission(RunState::Working, 3_000);
        let mut asks = mission(RunState::Working, 1_000);
        asks.facts.push(Fact {
            question: "Are you over 18?".into(),
            ..Default::default()
        });
        let handoff = mission(
            RunState::Handoff {
                message: "Solve the captcha".into(),
            },
            2_000,
        );
        let mut taken = mission(RunState::Working, 2_500);
        taken.taken = true;
        assert_eq!(
            want_of(&[("w", &working), ("h", &handoff)], 4_000),
            (Want::Handoff, Some("h"))
        );
        assert_eq!(
            want_of(&[("w", &working), ("t", &taken)], 4_000),
            (Want::Taken, Some("t"))
        );
        // A question waiting for the person outranks a run at work and the tab they hold.
        assert_eq!(
            want_of(&[("w", &working), ("t", &taken), ("q", &asks)], 4_000),
            (Want::NeedsYou, Some("q"))
        );
    }
}
