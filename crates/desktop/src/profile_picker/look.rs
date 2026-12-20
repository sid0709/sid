//! What the Sid Profiles window is drawn with, as the canvas draws it: a warm grey ground, white cards
//! with a hairline ring, the accent blue of its buttons, and each profile's colour as a ring with a
//! pale tint inside and a deep shade for its initials. The dark theme takes the tokens' own.

use design_tokens::Tokens;
use gpui::{BoxShadow, Rgba, point, px, rgb};

/// Each profile colour's pale tint and deep shade, in the order of `PROFILE_COLORS` (blue, pink,
/// sky, purple, teal, orange).
const TINTS: [u32; 6] = [0xE3EDFD, 0xFCE6F1, 0xE6F1FC, 0xEFE9FC, 0xE0F2EC, 0xFCEEDF];
const DEEPS: [u32; 6] = [0x1F4FA8, 0x9C2361, 0x235F99, 0x5532B0, 0x1C6A53, 0x8A4B0E];

#[derive(Clone, Copy)]
pub(super) struct Look {
    pub(super) dark: bool,
    pub(super) tk: Tokens,
    /// The window's ground, and the footer's.
    pub(super) ground: Rgba,
    pub(super) footer: Rgba,
    /// The line over the footer.
    pub(super) footer_line: Rgba,
    /// A card, its ring, and both under the pointer.
    pub(super) card: Rgba,
    pub(super) ring: Rgba,
    pub(super) card_hover: Rgba,
    pub(super) ring_hover: Rgba,
    /// The add card's ground and dashed-looking rim, at rest and under the pointer.
    pub(super) add: Rgba,
    pub(super) add_rim: Rgba,
    pub(super) add_hover: Rgba,
    pub(super) add_rim_hover: Rgba,
    /// The add card's disc.
    pub(super) add_disc: Rgba,
    /// The accent of the window's buttons, its rim and its wash under the pointer.
    pub(super) accent: Rgba,
    pub(super) accent_rim: Rgba,
    pub(super) accent_wash: Rgba,
    /// A grey pill (a card's tag), and the wash of a row under the pointer.
    pub(super) grey: Rgba,
    /// A line inside a card or a sheet.
    pub(super) line: Rgba,
    /// What lies over the window under a sheet.
    pub(super) scrim: Rgba,
    /// The red of removing.
    pub(super) danger: Rgba,
    /// The green of an open profile.
    pub(super) open_wash: Rgba,
    pub(super) open_ink: Rgba,
    pub(super) open_dot: Rgba,
}

fn alpha(color: u32, alpha: f32) -> Rgba {
    Rgba {
        a: alpha,
        ..rgb(color)
    }
}

impl Look {
    pub(super) fn of(dark: bool) -> Self {
        let tk = Tokens::of(dark);
        if dark {
            Self {
                dark,
                tk,
                ground: tk.frame_plain,
                footer: rgb(0x22201D),
                footer_line: tk.hairline_card,
                card: tk.card,
                ring: tk.hairline_card,
                card_hover: rgb(0x2D2A26),
                ring_hover: tk.overlay_edge,
                add: alpha(0xFFFFFF, 0.04),
                add_rim: alpha(0xFFFFFF, 0.18),
                add_hover: alpha(0xFFFFFF, 0.07),
                add_rim_hover: alpha(0xFFFFFF, 0.28),
                add_disc: alpha(0x7FB2FF, 0.16),
                accent: tk.link,
                accent_rim: alpha(0x7FB2FF, 0.45),
                accent_wash: alpha(0x7FB2FF, 0.1),
                grey: alpha(0xFFFFFF, 0.08),
                line: tk.hairline_card,
                scrim: alpha(0x000000, 0.5),
                danger: tk.error,
                open_wash: alpha(0x24BB5E, 0.2),
                open_ink: rgb(0x7FE3A1),
                open_dot: rgb(0x3DD07A),
            }
        } else {
            Self {
                dark,
                tk,
                ground: rgb(0xECEAE5),
                footer: rgb(0xF8F7F5),
                footer_line: rgb(0xE2E0DA),
                card: rgb(0xFFFFFF),
                ring: rgb(0xDCE3E8),
                card_hover: rgb(0xF8F7F5),
                ring_hover: rgb(0xC9D3DB),
                add: alpha(0xFFFFFF, 0.3),
                add_rim: rgb(0xC3CAD2),
                add_hover: alpha(0xFFFFFF, 0.55),
                add_rim_hover: rgb(0xA4B0BC),
                add_disc: rgb(0xE8EEFF),
                accent: rgb(0x0064E0),
                accent_rim: alpha(0x0064E0, 0.45),
                accent_wash: alpha(0x0064E0, 0.06),
                grey: rgb(0xF1F1F0),
                line: rgb(0xEBEFF2),
                scrim: alpha(0x15110C, 0.32),
                danger: rgb(0xB42318),
                open_wash: alpha(0x24BB5E, 0.12),
                open_ink: rgb(0x09441F),
                open_dot: rgb(0x0D8626),
            }
        }
    }

    /// The pale tint inside a profile's mark and the deep shade of its initials, for the colour
    /// `index` of `PROFILE_COLORS`. The dark theme lays the colour faintly instead.
    pub(super) fn tint(self, index: usize, color: u32) -> (Rgba, Rgba) {
        let index = index % TINTS.len();
        if self.dark {
            (alpha(color, 0.18), rgb(color))
        } else {
            (rgb(TINTS[index]), rgb(DEEPS[index]))
        }
    }

    /// Under a card at rest, and under the pointer.
    pub(super) fn card_shadow(self, hover: bool) -> Vec<BoxShadow> {
        if hover {
            vec![
                ring(self.ring_hover, 1.),
                shadow(alpha(0x15110C, if self.dark { 0.4 } else { 0.08 }), 6., 18.),
            ]
        } else {
            vec![ring(self.ring, 1.)]
        }
    }

    /// Under a menu, a sheet and a dialog.
    pub(super) fn pop_shadow(self) -> Vec<BoxShadow> {
        vec![
            ring(self.ring, 1.),
            shadow(
                alpha(0x15110C, if self.dark { 0.5 } else { 0.14 }),
                10.,
                28.,
            ),
        ]
    }

    pub(super) fn sheet_shadow(self) -> Vec<BoxShadow> {
        vec![
            ring(alpha(0x053659, if self.dark { 0.2 } else { 0.08 }), 1.),
            shadow(
                alpha(0x15110C, if self.dark { 0.6 } else { 0.28 }),
                24.,
                60.,
            ),
        ]
    }
}

/// A ring `width` wide round an element, as CSS's `0 0 0 {width}px`.
pub(super) fn ring(color: Rgba, width: f32) -> BoxShadow {
    BoxShadow {
        color: color.into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(width),
    }
}

/// A shadow as CSS's `0 {y}px {blur}px`, its blur as the deviation GPUI takes.
pub(super) fn shadow(color: Rgba, y: f32, blur: f32) -> BoxShadow {
    BoxShadow {
        color: color.into(),
        offset: point(px(0.), px(y)),
        blur_radius: design_tokens::blur_radius(blur),
        spread_radius: px(0.),
    }
}
