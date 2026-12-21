//! Sid's own blue where it is used beside the mark, as the canvas draws the default-browser card:
//! the tile the mark stands on, and the button that is Sid's to press.

use gpui::Rgba;

use crate::{Layer, SID_BLUE, themes::hex, themes::rgba};

/// The button under the pointer, a step darker than the mark's blue.
pub const HOVER: Rgba = hex(0x2F55D4);
/// What is written on the blue.
pub const ON: Rgba = hex(0xFFFFFF);

/// The ground the mark stands on: the blue, faint, and a little stronger in dark.
pub fn wash(dark: bool) -> Rgba {
    Rgba {
        a: if dark { 0.16 } else { 0.1 },
        ..SID_BLUE
    }
}

/// Under the blue button: a hairline of shadow, and a glow of its own colour.
pub const GLOW: &[Layer] = &[
    Layer {
        y: 1.,
        blur: 1.,
        spread: 0.,
        color: rgba(0x000000, 0.1),
    },
    Layer {
        y: 3.,
        blur: 8.,
        spread: 0.,
        color: rgba(0x3D6CF5, 0.3),
    },
];
