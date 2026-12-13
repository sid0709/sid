//! The tab overview's grid: how many cards fit across the window and how wide each one is, so the
//! row fills the width the way Safari's does instead of leaving a column of empty space.

/// Space beside the grid, between cards across and down, and above and below it.
pub(super) const SIDE: f32 = 40.;
pub(super) const GAP_X: f32 = 28.;
pub(super) const GAP_Y: f32 = 30.;
pub(super) const TOP: f32 = 12.;
pub(super) const BOTTOM: f32 = 40.;

/// The narrowest and widest a card is, and the most cards in a row.
const MIN_CARD: f32 = 220.;
const MAX_CARD: f32 = 340.;
const MAX_COLUMNS: usize = 6;

/// A picture is as tall as a 16:10 page.
const PICTURE_RATIO: f32 = 10. / 16.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Grid {
    pub(super) columns: usize,
    pub(super) card: f32,
}

impl Grid {
    /// How wide a full row is: the grid is this wide and centred.
    pub(super) fn span(self) -> f32 {
        self.card * self.columns as f32 + GAP_X * (self.columns.saturating_sub(1)) as f32
    }

    pub(super) fn picture_height(self) -> f32 {
        (self.card * PICTURE_RATIO).round()
    }
}

/// The grid for a window `width` points wide: as many columns as fit at the narrowest card, then
/// cards as wide as fills the row, never wider than `MAX_CARD`.
pub(super) fn grid(width: f32) -> Grid {
    let room = (width - 2. * SIDE).max(MIN_CARD);
    let fit = ((room + GAP_X) / (MIN_CARD + GAP_X)).floor() as usize;
    let columns = fit.clamp(1, MAX_COLUMNS);
    let card = ((room - GAP_X * (columns - 1) as f32) / columns as f32)
        .clamp(MIN_CARD.min(room), MAX_CARD)
        .floor();
    Grid { columns, card }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_narrow_window_has_one_card() {
        let g = grid(300.);
        assert_eq!(g.columns, 1);
        assert!(g.card <= 300. - 2. * SIDE + 1.);
    }

    #[test]
    fn cards_fill_the_row() {
        let width = 1280.;
        let g = grid(width);
        assert_eq!(g.columns, 4);
        assert!(g.span() <= width - 2. * SIDE);
        assert!(width - 2. * SIDE - g.span() < 4.);
    }

    #[test]
    fn a_wide_window_caps_card_width_and_columns() {
        let g = grid(4000.);
        assert_eq!(g.columns, MAX_COLUMNS);
        assert_eq!(g.card, MAX_CARD);
    }

    #[test]
    fn pictures_are_sixteen_by_ten() {
        let g = Grid {
            columns: 1,
            card: 320.,
        };
        assert_eq!(g.picture_height(), 200.);
    }
}
