//! The files of a chat, as the agent's panel and the Full Agent draw them: the card of a file a run made, with what can
//! be done with it, and the small one of a file the person hands over. The line round both is that of a chip of a run's
//! card (`run::Colors::chip_line`).

use gpui::{Pixels, px};

/// The card: the room round what is in it, and between its parts.
pub const PAD_X: Pixels = px(12.);
pub const PAD_Y: Pixels = px(10.);
pub const GAP: Pixels = px(12.);
/// The tile with the file's mark, as high as its name with its kind under it.
pub const TILE: Pixels = px(38.);
pub const TILE_RADIUS: Pixels = px(11.);
pub const MARK: f32 = 18.;
/// What can be done with the file, at the card's end.
pub const BUTTON: Pixels = px(28.);

/// The small card, which stands beside others of its size.
pub mod small {
    use gpui::{Pixels, px};

    pub const WIDTH: Pixels = px(168.);
    pub const HEIGHT: Pixels = px(44.);
    pub const PAD: Pixels = px(6.);
    pub const GAP: Pixels = px(8.);
    pub const TILE: Pixels = px(32.);
    pub const TILE_RADIUS: Pixels = px(8.);
    pub const MARK: f32 = 16.;
    /// What takes the file back.
    pub const BUTTON: Pixels = px(20.);
    /// Between two of them.
    pub const BETWEEN: Pixels = px(6.);
    /// How high the rows of a box's files stand before they scroll: three, and half of the next to show that there are more.
    pub const MOST: Pixels = px(172.);
}
