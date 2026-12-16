//! Full Agent's colours and shadows, light and dark (docs/full-agent-harness.md §12): a cool ground, glass panels,
//! one accent for what the person can act on and for what Sid is using, green for done and amber for what waits on
//! the person's leave.

use gpui::{BoxShadow, Hsla, Rgba, point, px};

pub(crate) fn hex_rgb(hex: u32) -> Rgba {
    Rgba {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

pub(crate) fn rgba_f(r: u8, g: u8, b: u8, a: f32) -> Rgba {
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a.clamp(0.0, 1.0),
    }
}

pub(crate) fn rgba_hsla(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    rgba_f(r, g, b, a).into()
}

pub(crate) fn clear() -> Rgba {
    rgba_f(0, 0, 0, 0.0)
}

#[derive(Clone, Copy)]
pub(crate) struct SfTheme {
    pub dark: bool,
    /// The window's ground.
    pub bg: Rgba,
    /// A panel, see-through over the ground.
    pub glass: Rgba,
    /// A card on a panel or on the ground.
    pub card: Rgba,
    /// A panel's edge.
    pub brd: Rgba,
    /// A quiet fill: a pressed control, a chip, a tile.
    pub raise: Rgba,
    pub ink: Rgba,
    pub ink2: Rgba,
    pub ink3: Rgba,
    pub hair: Rgba,
    pub hair2: Rgba,
    /// A trace of the board that is not in use.
    pub wire: Rgba,
    pub acc: Rgba,
    /// The accent as text on the ground or on a card.
    pub act: Rgba,
    pub accs: Rgba,
    pub accm: Rgba,
    /// Text on the accent.
    pub on: Rgba,
    pub ok: Rgba,
    pub ok_soft: Rgba,
    /// What waits on the person's leave, or is in their hands.
    pub warn: Rgba,
    pub warn_soft: Rgba,
    acc_rgb: (u8, u8, u8),
    neu: (u8, u8, u8),
}

impl SfTheme {
    pub(crate) fn get(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg: hex_rgb(0x06080E),
                glass: rgba_f(20, 24, 38, 0.72),
                card: hex_rgb(0x171B28),
                brd: rgba_f(255, 255, 255, 0.09),
                raise: hex_rgb(0x232838),
                ink: hex_rgb(0xEDF0FA),
                ink2: hex_rgb(0xAEB5C7),
                ink3: hex_rgb(0x8E96AC),
                hair: rgba_f(255, 255, 255, 0.09),
                hair2: rgba_f(255, 255, 255, 0.18),
                wire: rgba_f(170, 182, 255, 0.34),
                acc: hex_rgb(0x8C99FF),
                act: hex_rgb(0xAAB4FF),
                accs: rgba_f(140, 153, 255, 0.14),
                accm: rgba_f(140, 153, 255, 0.38),
                on: hex_rgb(0x0D1222),
                ok: hex_rgb(0x5AD6A6),
                ok_soft: rgba_f(90, 214, 166, 0.13),
                warn: hex_rgb(0xF3C57F),
                warn_soft: rgba_f(243, 197, 127, 0.16),
                acc_rgb: (140, 153, 255),
                neu: (170, 182, 255),
            }
        } else {
            Self {
                dark: false,
                bg: hex_rgb(0xF4F6FA),
                glass: rgba_f(255, 255, 255, 0.72),
                card: hex_rgb(0xFFFFFF),
                brd: rgba_f(255, 255, 255, 0.95),
                raise: hex_rgb(0xECEEF5),
                ink: hex_rgb(0x0D1222),
                ink2: hex_rgb(0x4A5165),
                ink3: hex_rgb(0x626A7E),
                hair: rgba_f(13, 18, 34, 0.08),
                hair2: rgba_f(13, 18, 34, 0.16),
                wire: rgba_f(30, 40, 90, 0.30),
                acc: hex_rgb(0x4A63FF),
                act: hex_rgb(0x3549D6),
                accs: rgba_f(74, 99, 255, 0.09),
                accm: rgba_f(74, 99, 255, 0.30),
                on: hex_rgb(0xFFFFFF),
                ok: hex_rgb(0x0B6E4A),
                ok_soft: rgba_f(11, 122, 82, 0.10),
                warn: hex_rgb(0x7A4700),
                warn_soft: hex_rgb(0xFFEFD0),
                acc_rgb: (74, 99, 255),
                neu: (30, 40, 90),
            }
        }
    }

    pub(crate) fn neu_alpha(&self, a: f32) -> Rgba {
        rgba_f(self.neu.0, self.neu.1, self.neu.2, a)
    }

    pub(crate) fn acc_alpha(&self, a: f32) -> Rgba {
        rgba_f(self.acc_rgb.0, self.acc_rgb.1, self.acc_rgb.2, a)
    }

    /// Under a panel and under the composer.
    pub(crate) fn panel_shadow(&self) -> Vec<BoxShadow> {
        if self.dark {
            vec![BoxShadow {
                color: rgba_hsla(0, 0, 0, 0.62),
                offset: point(px(0.), px(16.)),
                blur_radius: px(38.),
                spread_radius: px(-14.),
            }]
        } else {
            vec![
                BoxShadow {
                    color: rgba_hsla(13, 18, 34, 0.04),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                },
                BoxShadow {
                    color: rgba_hsla(30, 40, 90, 0.20),
                    offset: point(px(0.), px(14.)),
                    blur_radius: px(34.),
                    spread_radius: px(-16.),
                },
            ]
        }
    }

    /// Under a mission's card, with the ring that says whether it is picked.
    pub(crate) fn card_shadow(&self, ring: Rgba) -> Vec<BoxShadow> {
        vec![
            BoxShadow {
                color: ring.into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(1.5),
            },
            BoxShadow {
                color: if self.dark {
                    rgba_hsla(0, 0, 0, 0.45)
                } else {
                    rgba_hsla(30, 40, 90, 0.18)
                },
                offset: point(px(0.), px(6.)),
                blur_radius: px(18.),
                spread_radius: px(-12.),
            },
        ]
    }

    /// A ring of the given colour and width round a control: the focus of the composer, a node in use.
    pub(crate) fn ring(&self, color: Rgba, width: f32) -> BoxShadow {
        BoxShadow {
            color: color.into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(width),
        }
    }

    pub(crate) fn glow(&self, y: f32, blur: f32, alpha: f32) -> BoxShadow {
        BoxShadow {
            color: self.acc_alpha(alpha).into(),
            offset: point(px(0.), px(y)),
            blur_radius: px(blur),
            spread_radius: px(-4.),
        }
    }
}
