//! Which clip plays for what the agent does.
//!
//! The app reads what the agent's missions call for (a [`Want`]) a few times a second and asks the director which
//! clip to show. A change of want can call for a one-shot first (a task arrives: the sloth gets up; a task is done:
//! it cheers), and a clip only hands over where its pass ends, so the sloth never jumps from the middle of one move
//! into another: every clip begins and ends on its standing pose.

use crate::clip::{CLIP_MS, Clip};

/// What the agent's missions call for, as the app reads them from the harness (`board::voice` and the missions'
/// cards).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Want {
    /// Nothing runs.
    #[default]
    Idle,
    /// A run began and has not said what it does yet: it reads the page.
    Looking,
    /// A run waits on the model.
    Thinking,
    /// A run is at work.
    Working,
    /// A run waits on the person: a question or an approval.
    NeedsYou,
    /// A run stopped for the person to act on the page.
    Handoff,
    /// The person holds a run's tab.
    Taken,
    /// A run has just ended done.
    Done,
    /// A run has just ended failed.
    Failed,
}

impl Want {
    fn at_work(self) -> bool {
        matches!(self, Self::Looking | Self::Thinking | Self::Working)
    }

    fn resting(self) -> bool {
        matches!(self, Self::Idle | Self::Done | Self::Failed)
    }
}

/// With nothing to do this long, the sloth falls asleep on its feet.
pub const SLEEP_AFTER_MS: u64 = 3 * 60 * 1000;
/// After a failure the sloth scratches its head this long, from the failure, before it rests.
pub const STUCK_MS: u64 = 20 * 1000;

/// The clip playing, and when it began.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Playing {
    pub clip: Clip,
    pub start_ms: u64,
}

/// Chooses the clip to show over time.
#[derive(Debug)]
pub struct Director {
    want: Want,
    /// When `want` began.
    since_ms: u64,
    playing: Playing,
    /// The clip playing plays once (a one-shot, or a dance asked for), and the loop follows when it ends.
    once: bool,
    /// The one-shot the last change of want called for, waiting for the clip playing to end its pass.
    next: Option<Clip>,
    /// When the director was last asked.
    seen_ms: u64,
}

impl Director {
    /// Starts on what is wanted now, with no reaction to it: the app has just opened.
    pub fn new(want: Want, now_ms: u64) -> Self {
        let mut director = Self {
            want,
            since_ms: now_ms,
            playing: Playing {
                clip: Clip::Idle,
                start_ms: now_ms,
            },
            once: false,
            next: None,
            seen_ms: now_ms,
        };
        director.playing.clip = director.loop_for(now_ms);
        director
    }

    /// The clip to show at `now_ms`, given what the agent calls for now.
    pub fn update(&mut self, want: Want, now_ms: u64) -> Playing {
        if want != self.want {
            if let Some(shot) = reaction(self.want, want) {
                self.next = Some(shot);
            }
            self.want = want;
            self.since_ms = now_ms;
        }
        if let Some(at) = self.handover(now_ms) {
            // A late tick (the app was busy or asleep) starts the next clip now rather than in its middle.
            let start_ms = if now_ms - at >= CLIP_MS { now_ms } else { at };
            if let Some(shot) = self.next.take() {
                self.playing = Playing {
                    clip: shot,
                    start_ms,
                };
                self.once = true;
            } else {
                let clip = self.loop_for(now_ms);
                if self.once || clip != self.playing.clip {
                    self.playing = Playing { clip, start_ms };
                    self.once = false;
                }
            }
        }
        self.seen_ms = now_ms;
        self.playing
    }

    /// One dance, at once (a double press on the sloth), then back to what the agent calls for.
    pub fn dance(&mut self, now_ms: u64) {
        if !self.once {
            self.playing = Playing {
                clip: Clip::Dancing,
                start_ms: now_ms,
            };
            self.once = true;
            self.seen_ms = now_ms;
        }
    }

    /// When the clip playing may hand over, if it has reached that point since the last ask: a one-shot at its
    /// end, a loop at the end of a pass.
    fn handover(&self, now_ms: u64) -> Option<u64> {
        let start = self.playing.start_ms;
        let elapsed = now_ms.saturating_sub(start);
        if self.once {
            return (elapsed >= CLIP_MS).then_some(start + CLIP_MS);
        }
        let before = self.seen_ms.saturating_sub(start) / CLIP_MS;
        let passes = elapsed / CLIP_MS;
        (passes > before).then_some(start + passes * CLIP_MS)
    }

    /// The loop for what is wanted now.
    fn loop_for(&self, now_ms: u64) -> Clip {
        let held = now_ms.saturating_sub(self.since_ms);
        match self.want {
            Want::Failed if held < STUCK_MS => Clip::Stuck,
            Want::Idle | Want::Done | Want::Failed if held >= SLEEP_AFTER_MS => Clip::Sleeping,
            Want::Idle | Want::Done | Want::Failed => Clip::Idle,
            Want::Looking => Clip::Looking,
            Want::Thinking => Clip::Thinking,
            Want::Working => Clip::Working,
            Want::NeedsYou => Clip::NeedsYou,
            Want::Handoff => Clip::Handoff,
            Want::Taken => Clip::Taken,
        }
    }
}

/// The one-shot a change of want calls for, if any.
fn reaction(from: Want, to: Want) -> Option<Clip> {
    match (from, to) {
        (_, Want::Done) => Some(Clip::Completed),
        (_, Want::Failed) => Some(Clip::Failed),
        (Want::Taken, to) if to.at_work() => Some(Clip::Resume),
        (from, to) if from.resting() && to.at_work() => Some(Clip::Wake),
        _ => None,
    }
}
