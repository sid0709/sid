//! What changes by itself in Full Agent, and how often the view is drawn for it (docs/ui-cpu.md). Nothing moves: the
//! view is drawn when something changes, when a note's time is over and once a minute, for what says how long ago.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::Context;

use super::AgentHome;

const MINUTE_MS: u64 = 60_000;

/// The wall clock, in milliseconds.
fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis() as u64)
}

impl AgentHome {
    /// When the view is to be drawn again for what changes by itself, `wall_ms` on the wall clock: when the note's
    /// time is over, and when the next minute begins, for what says how long ago. The sooner of these.
    pub(crate) fn next_beat_at(&self, wall_ms: u64) -> Duration {
        let mut beat = Duration::from_millis(MINUTE_MS - wall_ms % MINUTE_MS + 20);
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
