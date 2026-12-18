//! What moves by itself in Full Agent, and how often the view is drawn for it (docs/ui-cpu.md). A panel that slides
//! is drawn at every refresh of the display, for the moment it slides. The board moves while a mission works: the
//! flow along its traces, Sid's breath, the drift of the ground, a step every `frame::STEP`, which draws only the
//! backdrop. With nothing at work it stands still, and the view is drawn only when something changes, when a note's
//! time is over and once a minute, for what says how long ago.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::Context;
use sid_harness::mission::board::Standing;

use super::{AgentHome, Panel};
use crate::frame;

const MINUTE_MS: u64 = 60_000;

/// The wall clock, in milliseconds.
fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

impl AgentHome {
    /// A side panel slides now: it is drawn at every frame until it is in place.
    pub(crate) fn sliding(&self) -> bool {
        if self.calm {
            return false;
        }
        let now = self.now_ms();
        self.left.sliding(now) || self.right.sliding(now)
    }

    /// A mission works: the board moves.
    pub(crate) fn lively(&self) -> bool {
        !self.calm
            && self
                .missions
                .iter()
                .any(|mission| mission.card.standing == Standing::Working)
    }

    /// The clock the board moves by, in milliseconds. It runs only while the board moves, so the board stays where
    /// it stopped and goes on from there.
    pub(crate) fn motion_ms(&self) -> f64 {
        self.motion_banked
            + self
                .motion_since
                .map_or(0.0, |since| since.elapsed().as_secs_f64() * 1000.0)
    }

    /// Starts the board's clock when a mission begins to work and stops it when none does. Called before a frame.
    pub(crate) fn follow_motion(&mut self) {
        match (self.lively(), self.motion_since) {
            (true, None) => self.motion_since = Some(Instant::now()),
            (false, Some(since)) => {
                self.motion_banked += since.elapsed().as_secs_f64() * 1000.0;
                self.motion_since = None;
            }
            _ => {}
        }
    }

    /// How far open a side panel is drawn, from 0 to 1: it slides, or is simply there when nothing is to move.
    pub(crate) fn panel_shown(&self, panel: &Panel) -> f32 {
        if self.calm {
            return if panel.is_open() { 1.0 } else { 0.0 };
        }
        panel.shown(self.now_ms())
    }

    /// When the view is to be drawn again for what moves by itself, `wall_ms` on the wall clock: in a step while a
    /// mission works, when the note's time is over, and when the next minute begins, for what says how long ago.
    /// The soonest of these.
    pub(crate) fn next_beat_at(&self, wall_ms: u64) -> Duration {
        let mut beat = Duration::from_millis(MINUTE_MS - wall_ms % MINUTE_MS + 20);
        if self.lively() {
            beat = beat.min(frame::STEP);
        }
        if let Some((_, until)) = &self.note {
            let left_ms = (until - self.now_ms()).max(0.0) + 1.0;
            beat = beat.min(Duration::from_secs_f64(left_ms / 1000.0));
        }
        beat
    }

    /// Draws the view again at its next beat (`next_beat_at`). One such frame is on its way at a time, unless one is
    /// wanted sooner than the one on its way.
    pub(crate) fn breathe(&mut self, cx: &mut Context<Self>) {
        let wait = self.next_beat_at(wall_ms());
        let due = Instant::now() + wait;
        if self.tick.is_some_and(|(_, on_its_way)| on_its_way <= due) {
            return;
        }
        self.ticks += 1;
        let number = self.ticks;
        self.tick = Some((number, due));
        let timer = cx.background_executor().timer(wait);
        cx.spawn(async move |home, cx| {
            timer.await;
            let _ = home.update(cx, |home, cx| home.beat(number, cx));
        })
        .detach();
    }

    /// A beat: the content is drawn again when the note's time is over or a new minute began; else only the
    /// backdrop takes its next step, and the content is kept.
    fn beat(&mut self, number: u64, cx: &mut Context<Self>) {
        if self
            .tick
            .is_some_and(|(on_its_way, _)| on_its_way == number)
        {
            self.tick = None;
        }
        let minute = wall_ms() / MINUTE_MS;
        let note_over = self
            .note
            .as_ref()
            .is_some_and(|(_, until)| self.now_ms() >= *until);
        if note_over {
            self.note = None;
        }
        if note_over || minute != self.drawn_minute {
            self.drawn_minute = minute;
            cx.notify();
        } else {
            self.backdrop.update(cx, |_, cx| cx.notify());
        }
    }
}
