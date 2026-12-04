use std::time::Instant;

#[derive(Clone, Copy, Default)]
pub(crate) struct Reveal {
    change: Option<(Instant, f32)>,
    shown: bool,
}

impl Reveal {
    pub(crate) fn at(shown: bool) -> Self {
        Self {
            change: None,
            shown,
        }
    }

    pub(crate) fn set(&mut self, shown: bool, now: Instant, seconds: f32) {
        if self.shown != shown {
            self.change = Some((now, self.sample(now, seconds).0));
            self.shown = shown;
        }
    }

    pub(crate) fn sample(self, now: Instant, seconds: f32) -> (f32, bool) {
        let target = if self.shown { 1. } else { 0. };
        let Some((start, from)) = self.change else {
            return (target, false);
        };
        let elapsed = now.saturating_duration_since(start).as_secs_f32();
        let duration = seconds * (target - from).abs().max(0.25);
        if elapsed >= duration {
            return (target, false);
        }
        let eased = 1. - (1. - elapsed / duration).powi(3);
        (from + (target - from) * eased, true)
    }
}
