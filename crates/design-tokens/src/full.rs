//! The Full Agent, as the canvas draws it: the day's rail at the left, the agent's panel at the
//! right, and between them the header, the wires over the page, the page and the missions under it.

use gpui::{Pixels, px};

/// The rail of the day, and the room it leaves on its left for the window's buttons.
pub const RAIL_WIDTH: Pixels = px(268.);
pub const RAIL_PAD_LEFT: Pixels = px(12.);
pub const RAIL_PAD: Pixels = px(8.);
/// A window narrower than this has no rail.
pub const RAIL_FROM: f32 = 1040.;
/// The agent's panel: this wide, and this far from the right of the window.
pub const PANEL_WIDTH: Pixels = px(420.);
pub const MARGIN: Pixels = px(8.);
/// The row at the top: the mission's name and what can be done with it, over the page, and the
/// profile over the panel.
pub const HEADER_HEIGHT: Pixels = px(40.);
/// The wires, from the header down to the page.
pub const WIRES_HEIGHT: Pixels = px(70.);
/// A node of the wires, and the wire under it.
pub const NODE_HEIGHT: Pixels = px(30.);
pub const WIRE: Pixels = px(2.);
/// The page's ring: the mark's colours round it while a mission works.
pub const RING: Pixels = px(3.);
/// The row of the missions, and one of them.
pub const DOCK_HEIGHT: Pixels = px(124.);
pub const DOCK_CARD_WIDTH: Pixels = px(256.);
pub const DOCK_CARD_HEIGHT: Pixels = px(112.);
pub const DOCK_NEW_WIDTH: Pixels = px(128.);
/// A mission's picture in its card.
pub const DOCK_PICTURE_WIDTH: Pixels = px(76.);
pub const DOCK_PICTURE_HEIGHT: Pixels = px(96.);
