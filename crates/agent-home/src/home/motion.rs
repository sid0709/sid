//! What changes by itself in Full Agent, and how often the view is drawn for it (docs/ui-cpu.md). The view is drawn
//! when something changes, when a note's time is over and once a minute, for what says how long ago. Only Sid's
//! cursor over the page moves (`view/pointer.rs`): while it glides or rings, a step every `frame::STEP`, and while its
//! mission works, for a soft ring now and then. Between those moments the view stands still.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::Context;
use sid_harness::mission::board::Standing;

use super::AgentHome;
use crate::{
    frame,
    view::pointer::{PULSE_EVERY, pulse},
};

const MINUTE_MS: u64 = 60_000;

/// The wall clock, in milliseconds.
fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

impl AgentHome {
    /// When the view is to be drawn again for what changes by itself, `wall_ms` on the wall clock: when the time of the
    /// note, or of what a file's card says, is over, and when the next minute begins, for what says how long ago. The
    /// soonest of these.
    pub(crate) fn next_beat_at(&self, wall_ms: u64) -> Duration {
        let mut beat = Duration::from_millis(MINUTE_MS - wall_ms % MINUTE_MS + 20);
        let note = self.note.as_ref().map(|(_, until)| *until);
        let said = self.said.as_ref().map(|said| said.until);
        for until in [note, said].into_iter().flatten() {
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

    /// A beat: the view is drawn again, for the note that is over or the minute that began.
    fn beat(&mut self, number: u64, cx: &mut Context<Self>) {
        if self
            .tick
            .is_some_and(|(on_its_way, _)| on_its_way == number)
        {
            self.tick = None;
        }
        if self
            .note
            .as_ref()
            .is_some_and(|(_, until)| self.now_ms() >= *until)
        {
            self.note = None;
        }
        self.drawn_minute = wall_ms() / MINUTE_MS;
        cx.notify();
    }
}

impl AgentHome {
    /// When the soft rings of Sid's cursor are counted from.
    pub(crate) fn cursor_epoch(&self) -> Instant {
        self.started
    }

    /// Takes where the run of the mission shown moved its cursor, and draws the view while the cursor moves.
    pub(crate) fn follow_pointer(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        if let Some((mission, pointer, css)) = self
            .shown()
            .and_then(|mission| Some((mission.key, mission.pointer?, mission.page_css?)))
        {
            self.glide.follow(mission, pointer, css, now);
        }
        self.keep_cursor_moving(now, cx);
    }

    /// When the view is drawn again for the cursor: a step away while it glides or rings, at its next soft ring while
    /// its mission works, and not while it stands still.
    fn cursor_due(&self, now: Instant) -> Option<Instant> {
        let mission = self.shown()?;
        if mission.pointer.is_none() || !self.glide.of(mission.key) {
            return None;
        }
        if self.glide.moving(now) {
            return Some(now + frame::STEP);
        }
        if mission.card.standing != Standing::Working {
            return None;
        }
        if pulse(self.started, now).is_some() {
            return Some(now + frame::STEP);
        }
        let every = PULSE_EVERY.as_millis();
        let into = now.saturating_duration_since(self.started).as_millis() % every;
        Some(now + Duration::from_millis((every - into) as u64))
    }

    /// Draws the view again when the cursor is due, and from there on while it moves. One such frame is on its way at
    /// a time, unless one is wanted sooner than the one on its way.
    fn keep_cursor_moving(&mut self, now: Instant, cx: &mut Context<Self>) {
        let Some(due) = self.cursor_due(now) else {
            return;
        };
        if self
            .cursor_tick
            .is_some_and(|(_, on_its_way)| on_its_way <= due)
        {
            return;
        }
        self.ticks += 1;
        let number = self.ticks;
        self.cursor_tick = Some((number, due));
        let timer = cx
            .background_executor()
            .timer(due.saturating_duration_since(now));
        cx.spawn(async move |home, cx| {
            timer.await;
            let _ = home.update(cx, |home, cx| {
                if home
                    .cursor_tick
                    .is_some_and(|(on_its_way, _)| on_its_way == number)
                {
                    home.cursor_tick = None;
                }
                cx.notify();
                home.keep_cursor_moving(Instant::now(), cx);
            });
        })
        .detach();
    }
}
