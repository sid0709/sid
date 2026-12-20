//! Where the guide's card stands: under System Settings' window, centred below the pane the person drags into (right
//! of its list of sections), and always on the screen. Plain geometry, so it is tested without a screen.

/// A rectangle on the screens, in points from the top left of the primary screen: the window server reports System
/// Settings' window so, and GPUI places windows so.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Frame {
    fn right(self) -> f64 {
        self.x + self.width
    }

    fn bottom(self) -> f64 {
        self.y + self.height
    }

    /// How much of `self` lies inside `other`.
    fn overlap(self, other: Frame) -> f64 {
        let width = self.right().min(other.right()) - self.x.max(other.x);
        let height = self.bottom().min(other.bottom()) - self.y.max(other.y);
        width.max(0.) * height.max(0.)
    }
}

/// The card, in points.
pub(super) const CARD_WIDTH: f64 = 420.;
pub(super) const CARD_HEIGHT: f64 = 216.;
/// Room round the card inside its window for the card's shadow, which the window does not cut.
pub(super) const MARGIN_X: f64 = 32.;
pub(super) const MARGIN_TOP: f64 = 20.;
pub(super) const MARGIN_BOTTOM: f64 = 48.;
/// System Settings' list of sections, left of the pane whose list takes the app.
const SIDEBAR: f64 = 230.;
/// Between the bottom of System Settings' window and the card.
const GAP: f64 = 10.;
/// The card keeps this far inside the screen's free area.
const INSET: f64 = 12.;

/// The guide's window: the card and the room round it.
pub(super) fn window_size() -> (f64, f64) {
    (
        CARD_WIDTH + 2. * MARGIN_X,
        CARD_HEIGHT + MARGIN_TOP + MARGIN_BOTTOM,
    )
}

/// The free area (screen less the menu bar and the Dock) that holds most of `settings`, else the first one.
pub(super) fn screen_of(settings: Frame, areas: &[Frame]) -> Option<Frame> {
    areas
        .iter()
        .copied()
        .max_by(|a, b| settings.overlap(*a).total_cmp(&settings.overlap(*b)))
        .filter(|area| settings.overlap(*area) > 0.)
        .or_else(|| areas.first().copied())
}

/// The top left of the card for System Settings' window `settings` on the free area `screen`: centred under the pane,
/// just below the window. Where the screen ends first it moves up over the window's bottom, and it never leaves the
/// free area.
pub(super) fn card_origin(settings: Frame, screen: Frame) -> (f64, f64) {
    let pane_x = settings.x + SIDEBAR.min(settings.width / 3.);
    let pane_width = settings.right() - pane_x;
    let x = pane_x + (pane_width - CARD_WIDTH) / 2.;
    let y = settings.bottom() + GAP;
    let x = x.clamp(
        screen.x + INSET,
        (screen.right() - CARD_WIDTH - INSET).max(screen.x + INSET),
    );
    let y = y.clamp(
        screen.y + INSET,
        (screen.bottom() - CARD_HEIGHT - INSET).max(screen.y + INSET),
    );
    (x.round(), y.round())
}

/// Where the guide's window stands while System Settings has no window yet: low in the middle of the free area.
pub(super) fn card_waiting(screen: Frame) -> (f64, f64) {
    (
        (screen.x + (screen.width - CARD_WIDTH) / 2.).round(),
        (screen.bottom() - CARD_HEIGHT - 4. * INSET).round(),
    )
}

/// The top left of the guide's window for a card at `card`.
pub(super) fn window_origin(card: (f64, f64)) -> (f64, f64) {
    (card.0 - MARGIN_X, card.1 - MARGIN_TOP)
}
