//! A side panel of Full Agent (Today, Missions): whether it is open, and how far it has slid. It opens by itself when
//! it has something to show, until the person opens or closes it themselves.

/// A side panel. It opens by itself when it has something to show, until the person opens or closes it.
#[derive(Clone, Copy)]
pub(crate) struct Panel {
    /// What the person last asked of it, and when.
    asked: Option<bool>,
    asked_ms: f64,
    open: bool,
    moved_ms: f64,
}

impl Panel {
    const SLIDE_MS: f64 = 380.0;

    pub(super) fn new() -> Self {
        Self {
            asked: None,
            asked_ms: 0.0,
            open: false,
            moved_ms: -10_000.0,
        }
    }

    pub(super) fn wants(&self, has_something: bool) -> bool {
        self.asked.unwrap_or(has_something)
    }

    pub(super) fn set(&mut self, open: bool, now_ms: f64) {
        if open != self.open {
            self.open = open;
            self.moved_ms = now_ms;
        }
    }

    pub(super) fn toggle(&mut self, now_ms: f64) {
        self.asked = Some(!self.open);
        self.asked_ms = now_ms;
    }

    /// What the person did asks for it open.
    pub(super) fn call(&mut self, now_ms: f64) {
        self.asked = Some(true);
        self.asked_ms = now_ms;
    }

    /// Whether the person asked for this one after `other`: the one that stays when there is room for one.
    pub(super) fn asked_after(&self, other: &Self) -> bool {
        self.asked_ms > other.asked_ms
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// How far open it is drawn, from 0 to 1, as it slides.
    pub(crate) fn shown(&self, now_ms: f64) -> f32 {
        let t = ((now_ms - self.moved_ms) / Self::SLIDE_MS).clamp(0.0, 1.0) as f32;
        let eased = 1.0 - (1.0 - t).powi(3);
        if self.open { eased } else { 1.0 - eased }
    }

    pub(crate) fn sliding(&self, now_ms: f64) -> bool {
        now_ms - self.moved_ms < Self::SLIDE_MS
    }
}

#[cfg(test)]
mod tests {
    use super::Panel;

    #[test]
    fn a_panel_opens_when_it_has_something_until_the_person_says_otherwise() {
        let mut panel = Panel::new();
        assert!(!panel.wants(false) && panel.wants(true));
        panel.set(true, 1_000.0);
        assert!(panel.is_open() && panel.sliding(1_100.0) && !panel.sliding(2_000.0));
        assert!(panel.shown(1_000.0) < 0.01 && panel.shown(2_000.0) > 0.99);
        // Closed by the person, it stays closed whatever it has.
        panel.toggle(3_000.0);
        assert!(!panel.wants(true));
        panel.set(false, 3_000.0);
        assert!(panel.shown(3_000.0) > 0.99 && panel.shown(4_000.0) < 0.01);
        panel.toggle(5_000.0);
        assert!(panel.wants(false));
    }

    #[test]
    fn a_panel_that_never_moved_is_drawn_where_it_is() {
        let panel = Panel::new();
        assert_eq!(panel.shown(0.0), 0.0);
        assert!(!panel.sliding(0.0));
    }
}
