//! How the side panel's column comes and goes: it widens from nothing when a panel opens and
//! narrows to nothing when it closes, eased out, as Chrome's side panel slides in. A panel opened
//! again while it closes, or another one opened in its place, goes on from the width it has.

use std::time::{Duration, Instant};

/// How long the column takes to open, and to close.
pub(super) const OPENING: Duration = Duration::from_millis(220);
pub(super) const CLOSING: Duration = Duration::from_millis(180);

/// The column on screen: the extension whose panel it holds, and how its width moves.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Shown {
    pub(super) id: String,
    pub(super) opening: bool,
    since: Instant,
    /// The width it moves from.
    from: f32,
}

impl Shown {
    /// How far it has come, eased out: 0 as it starts, 1 once it is there.
    pub(super) fn progress(&self, now: Instant) -> f32 {
        let span = if self.opening { OPENING } else { CLOSING };
        let part = (now.saturating_duration_since(self.since).as_secs_f32() / span.as_secs_f32())
            .clamp(0., 1.);
        1. - (1. - part).powi(3)
    }

    /// Its width now: on its way to `target` while it opens, to nothing while it closes.
    pub(super) fn width(&self, target: f32, now: Instant) -> f32 {
        let progress = self.progress(now);
        if self.opening {
            self.from + (target - self.from) * progress
        } else {
            self.from * (1. - progress)
        }
    }

    /// Open and at its full width: the panel's page can go over it.
    pub(super) fn settled(&self, now: Instant) -> bool {
        self.opening && self.progress(now) >= 1.
    }
}

/// What the column is at `now`, after `shown`, for the panel the engine has open (`open`):
/// opening for a panel that came, closing for one that went, gone once it has closed.
pub(super) fn follow(
    shown: Option<Shown>,
    open: Option<&str>,
    target: f32,
    now: Instant,
) -> Option<Shown> {
    match (shown, open) {
        (Some(shown), Some(id)) if shown.id == id && shown.opening => Some(shown),
        (shown, Some(id)) => {
            let from = shown.as_ref().map_or(0., |shown| shown.width(target, now));
            Some(Shown {
                id: id.to_owned(),
                opening: true,
                since: now,
                from,
            })
        }
        (Some(shown), None) if shown.opening => Some(Shown {
            from: shown.width(target, now),
            opening: false,
            since: now,
            ..shown
        }),
        (Some(shown), None) => (shown.progress(now) < 1.).then_some(shown),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "ehmpdhcjoifgkbmibklpgogfocafcgin";

    #[test]
    fn the_column_opens_from_nothing_and_settles_at_its_width() {
        let start = Instant::now();
        let shown = follow(None, Some(ID), 360., start).unwrap();
        assert!(shown.opening);
        assert_eq!(shown.width(360., start), 0.);
        let midway = shown.width(360., start + OPENING / 2);
        assert!(midway > 180. && midway < 360., "eased out: {midway}");
        assert!(!shown.settled(start + OPENING / 2));
        assert_eq!(shown.width(360., start + OPENING), 360.);
        assert!(shown.settled(start + OPENING));
        // Nothing changes while the same panel stays open.
        let later = start + OPENING * 3;
        assert_eq!(
            follow(Some(shown.clone()), Some(ID), 360., later),
            Some(shown)
        );
    }

    #[test]
    fn the_column_closes_from_where_it_is_and_then_is_gone() {
        let start = Instant::now();
        let open = follow(None, Some(ID), 360., start).unwrap();
        let closed_at = start + OPENING;
        let closing = follow(Some(open), None, 360., closed_at).unwrap();
        assert!(!closing.opening && !closing.settled(closed_at));
        assert_eq!(closing.width(360., closed_at), 360.);
        let midway = closing.width(360., closed_at + CLOSING / 2);
        assert!(midway > 0. && midway < 180., "eased out: {midway}");
        // Still drawn while it narrows, gone once it has.
        assert!(follow(Some(closing.clone()), None, 360., closed_at + CLOSING / 2).is_some());
        assert_eq!(follow(Some(closing), None, 360., closed_at + CLOSING), None);
        assert_eq!(follow(None, None, 360., closed_at), None);
    }

    #[test]
    fn opening_again_or_another_panel_goes_on_from_the_width_it_has() {
        let start = Instant::now();
        let open = follow(None, Some(ID), 360., start).unwrap();
        let closing = follow(Some(open), None, 360., start + OPENING).unwrap();
        let again_at = start + OPENING + CLOSING / 2;
        let left = closing.width(360., again_at);
        let again = follow(Some(closing), Some(ID), 360., again_at).unwrap();
        assert!(again.opening);
        assert_eq!(again.width(360., again_at), left);
        // Another extension's panel in place of a settled one keeps the column's width.
        let other = follow(Some(again), Some("other"), 360., again_at + OPENING).unwrap();
        assert_eq!(other.id, "other");
        assert_eq!(other.width(360., again_at + OPENING), 360.);
    }
}
