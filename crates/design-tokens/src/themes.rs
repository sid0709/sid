//! The two themes' values, as the canvas has them. Dark is not drawn on its own: hairlines are
//! a pale blue at 1.15 times the light alpha, ink fills a pale cream at 1.3 times and .01 more,
//! and a shadow's black is 2.2 times as strong and .06 more (an ink shadow 2 times and .06 more),
//! .72 at most. The tests hold these rules.

use gpui::Rgba;

use crate::{Layer, Tokens};

/// A colour from its hex, `0xRRGGBB`, and its alpha.
pub(crate) const fn rgba(rgb: u32, a: f32) -> Rgba {
    Rgba {
        r: ((rgb >> 16) & 0xff) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a,
    }
}

pub(crate) const fn hex(rgb: u32) -> Rgba {
    rgba(rgb, 1.)
}

const fn layer(y: f32, blur: f32, color: Rgba) -> Layer {
    Layer {
        y,
        blur,
        spread: 0.,
        color,
    }
}

/// A hairline round a box, as the canvas draws it with `box-shadow: 0 0 0 1px`.
const fn ring(color: Rgba) -> Layer {
    Layer {
        y: 0.,
        blur: 0.,
        spread: 1.,
        color,
    }
}

/// The light theme's hairlines are this blue, its ink fills and ink shadows this ink.
const HAIR: u32 = 0x053659;
const INK: u32 = 0x15110C;
const BLACK: u32 = 0x000000;
/// The dark theme's hairlines and ink fills.
const DARK_HAIR: u32 = 0xE1EBF5;
const DARK_INK: u32 = 0xF2EDE6;

pub const LIGHT: Tokens = Tokens {
    dark: false,

    card: hex(0xFFFFFF),
    panel: hex(0xFBF9F5),
    tile: hex(0xF3EFE7),
    frame: hex(0xF3E8D2),
    frame_plain: hex(0xECEAE5),

    ink: hex(INK),
    ink_secondary: hex(0x445564),
    ink_icon: hex(0x4E606F),
    ink_tertiary: hex(0x6A7785),
    ink_disabled: hex(0xA4B0BC),

    hairline_faint: rgba(HAIR, 0.06),
    hairline: rgba(HAIR, 0.08),
    hairline_card: rgba(HAIR, 0.1),
    hairline_control: rgba(HAIR, 0.14),
    hairline_strong: rgba(HAIR, 0.16),
    overlay_edge: rgba(HAIR, 0.18),

    fill_chip: rgba(INK, 0.05),
    fill_hover: rgba(INK, 0.06),
    hover_ghost: rgba(HAIR, 0.06),
    fill_track: rgba(INK, 0.07),

    primary: hex(INK),
    primary_hover: hex(0x2E2820),
    primary_disabled: hex(0xC3CAD2),
    on_primary: hex(0xFFFFFF),
    switch_off: hex(0xC3CAD2),
    switch_on: hex(INK),
    switch_knob: hex(0xFFFFFF),
    selection: rgba(0x0064E0, 0.24),

    link: hex(0x0064E0),
    link_wash: rgba(0x0171E3, 0.1),
    success: hex(0x0D8626),
    success_dot: hex(0x24BB5E),
    success_wash: rgba(0x24BB5E, 0.14),
    waiting: hex(0x753F07),
    waiting_dot: hex(0xE2A400),
    waiting_wash: rgba(0xE2A400, 0.16),
    error: hex(0xB42318),
    error_dot: hex(0xE5484D),
    error_wash: rgba(0xB42318, 0.1),
    memory: hex(0x7952FF),
    memory_wash: rgba(0x7952FF, 0.1),

    shadow_card: &[
        layer(1., 2., rgba(BLACK, 0.06)),
        layer(2., 6., rgba(BLACK, 0.08)),
    ],
    shadow_chip: &[
        layer(1., 1., rgba(BLACK, 0.06)),
        layer(2., 6., rgba(BLACK, 0.08)),
    ],
    shadow_soft: &[layer(1., 2., rgba(BLACK, 0.04))],
    card_edge: &[ring(rgba(HAIR, 0.08)), layer(1., 2., rgba(BLACK, 0.04))],
    chosen_edge: &[ring(rgba(HAIR, 0.08)), layer(1., 2., rgba(BLACK, 0.05))],
    shadow_chosen: &[layer(1., 2., rgba(BLACK, 0.05))],
    shadow_knob: &[layer(1., 2., rgba(BLACK, 0.22))],
    shadow_pop: &[
        layer(2., 2., rgba(BLACK, 0.06)),
        layer(12., 32., rgba(INK, 0.18)),
    ],
    shadow_sheet: &[
        layer(2., 2., rgba(BLACK, 0.06)),
        layer(16., 40., rgba(INK, 0.2)),
    ],
    pop_edge: &[
        ring(rgba(HAIR, 0.08)),
        layer(2., 2., rgba(BLACK, 0.06)),
        layer(12., 32., rgba(INK, 0.18)),
    ],
    sheet_edge: &[
        ring(rgba(HAIR, 0.08)),
        layer(2., 2., rgba(BLACK, 0.06)),
        layer(16., 40., rgba(INK, 0.2)),
    ],
    dialog_edge: &[
        ring(rgba(HAIR, 0.08)),
        layer(2., 2., rgba(BLACK, 0.06)),
        layer(18., 44., rgba(INK, 0.22)),
    ],
    pane_edge: &[
        ring(rgba(INK, 0.05)),
        layer(1., 2., rgba(BLACK, 0.05)),
        layer(4., 16., rgba(BLACK, 0.05)),
    ],
    row_edge: &[
        layer(1., 1., rgba(BLACK, 0.06)),
        layer(2., 6., rgba(BLACK, 0.08)),
    ],
    shadow_field: &[layer(2., 8., rgba(BLACK, 0.06))],
    scrim: rgba(INK, 0.22),
};

pub const DARK: Tokens = Tokens {
    dark: true,

    card: hex(0x272420),
    panel: hex(0x2D2A25),
    tile: hex(0x36322C),
    frame: hex(0x1E1A16),
    frame_plain: hex(0x1C1B19),

    ink: hex(DARK_INK),
    ink_secondary: hex(0xB6BFC8),
    ink_icon: hex(0xA6B1BC),
    ink_tertiary: hex(0x8E99A5),
    ink_disabled: hex(0x6A7480),

    hairline_faint: rgba(DARK_HAIR, 0.069),
    hairline: rgba(DARK_HAIR, 0.092),
    hairline_card: rgba(DARK_HAIR, 0.115),
    hairline_control: rgba(DARK_HAIR, 0.161),
    hairline_strong: rgba(DARK_HAIR, 0.184),
    overlay_edge: rgba(DARK_HAIR, 0.207),

    fill_chip: rgba(DARK_INK, 0.075),
    fill_hover: rgba(DARK_INK, 0.088),
    hover_ghost: rgba(DARK_HAIR, 0.069),
    fill_track: rgba(DARK_INK, 0.101),

    primary: hex(DARK_INK),
    primary_hover: hex(0xFFFFFF),
    primary_disabled: hex(0x4D525A),
    on_primary: hex(0x272420),
    switch_off: hex(0x4D525A),
    switch_on: hex(DARK_INK),
    switch_knob: hex(0x272420),
    selection: rgba(0x7FB2FF, 0.336),

    link: hex(0x7FB2FF),
    link_wash: rgba(0x7FB2FF, 0.14),
    success: hex(0x63D182),
    success_dot: hex(0x45D07B),
    success_wash: rgba(0x45D07B, 0.189),
    waiting: hex(0xF3CA7C),
    waiting_dot: hex(0xEEB63F),
    waiting_wash: rgba(0xEEB63F, 0.208),
    error: hex(0xFF938A),
    error_dot: hex(0xFF7478),
    error_wash: rgba(0xFF938A, 0.135),
    memory: hex(0xAA91FF),
    memory_wash: rgba(0xAA91FF, 0.14),

    shadow_card: &[
        layer(1., 2., rgba(BLACK, 0.192)),
        layer(2., 6., rgba(BLACK, 0.236)),
    ],
    shadow_chip: &[
        layer(1., 1., rgba(BLACK, 0.192)),
        layer(2., 6., rgba(BLACK, 0.236)),
    ],
    shadow_soft: &[layer(1., 2., rgba(BLACK, 0.148))],
    card_edge: &[
        ring(rgba(DARK_HAIR, 0.092)),
        layer(1., 2., rgba(BLACK, 0.148)),
    ],
    chosen_edge: &[
        ring(rgba(DARK_HAIR, 0.092)),
        layer(1., 2., rgba(BLACK, 0.17)),
    ],
    shadow_chosen: &[layer(1., 2., rgba(BLACK, 0.17))],
    shadow_knob: &[layer(1., 2., rgba(BLACK, 0.544))],
    shadow_pop: &[
        layer(2., 2., rgba(BLACK, 0.192)),
        layer(12., 32., rgba(BLACK, 0.42)),
    ],
    shadow_sheet: &[
        layer(2., 2., rgba(BLACK, 0.192)),
        layer(16., 40., rgba(BLACK, 0.46)),
    ],
    pop_edge: &[
        ring(rgba(DARK_HAIR, 0.092)),
        layer(2., 2., rgba(BLACK, 0.192)),
        layer(12., 32., rgba(BLACK, 0.42)),
    ],
    sheet_edge: &[
        ring(rgba(DARK_HAIR, 0.092)),
        layer(2., 2., rgba(BLACK, 0.192)),
        layer(16., 40., rgba(BLACK, 0.46)),
    ],
    dialog_edge: &[
        ring(rgba(DARK_HAIR, 0.092)),
        layer(2., 2., rgba(BLACK, 0.192)),
        layer(18., 44., rgba(BLACK, 0.5)),
    ],
    pane_edge: &[
        ring(rgba(DARK_INK, 0.075)),
        layer(1., 2., rgba(BLACK, 0.17)),
        layer(4., 16., rgba(BLACK, 0.17)),
    ],
    row_edge: &[
        layer(1., 1., rgba(BLACK, 0.192)),
        layer(2., 6., rgba(BLACK, 0.236)),
    ],
    shadow_field: &[layer(2., 8., rgba(BLACK, 0.192))],
    scrim: rgba(BLACK, 0.5),
};
