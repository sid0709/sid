//! The card of a run in the agent's panel, as the canvas draws it: its measures, and the colours that are its own. How
//! a run stands is the edge round its card; the marks say how each of its steps went, and the bar how far its plan is.

use gpui::{Pixels, Rgba, px};

use crate::{
    Layer,
    themes::{hex, rgba},
};

pub const PAD: Pixels = px(14.);
pub const RADIUS: Pixels = px(18.);
/// Between the parts of the card.
pub const GAP: Pixels = px(12.);
/// The title's line, which its dot stands in the middle of.
pub const TITLE_LINE: Pixels = px(20.);
pub const HEAD_GAP: Pixels = px(8.);
pub const DOT: Pixels = px(8.);
pub const STATUS_HEIGHT: Pixels = px(22.);
/// The bar of a plan: a segment for each of its stages.
pub const SEGMENT: Pixels = px(4.);
pub const SEGMENT_GAP: Pixels = px(3.);
/// Between two steps, and between a step's mark and its words.
pub const STEP_GAP: Pixels = px(9.);
pub const MARK_GAP: Pixels = px(10.);
/// The place of a mark, the circle in it, and the ring of a step that is on or to come.
pub const MARK_WIDTH: Pixels = px(18.);
pub const MARK_HEIGHT: Pixels = px(20.);
pub const RING: f32 = 14.;
/// Something under a step: what it used and the site it is on, and what the person said meanwhile.
pub const CHIP_HEIGHT: Pixels = px(24.);
pub const SAID_HEIGHT: Pixels = px(22.);
/// What folds a part of the card, and the buttons at its foot.
pub const FOLD_HEIGHT: Pixels = px(26.);
pub const BUTTON_HEIGHT: Pixels = px(30.);
pub const BUTTON_GAP: Pixels = px(6.);

/// The card's own colours in one theme. The others it has are the tokens'.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    /// The tick of a step that is done, and the circle behind it.
    pub tick: Rgba,
    pub tick_wash: Rgba,
    /// The circle of the step the run waits at for the person, and of the one it failed at.
    pub waiting_wash: Rgba,
    pub failed_wash: Rgba,
    /// The segment of the stage the run is at, and of those to come.
    pub running: Rgba,
    pub to_come: Rgba,
    /// Round a chip.
    pub chip_line: Rgba,
    /// Round the card of a run that is over or in the person's hands, and of one at work, waiting for the person or
    /// failed.
    pub edge: &'static [Layer],
    pub edge_working: &'static [Layer],
    pub edge_waiting: &'static [Layer],
    pub edge_failed: &'static [Layer],
}

impl Colors {
    /// The colours of the theme a card is drawn in.
    pub const fn of(dark: bool) -> Self {
        if dark { DARK } else { LIGHT }
    }
}

/// A line round the card that takes no room.
const fn ring(width: f32, color: Rgba) -> Layer {
    Layer {
        y: 0.,
        blur: 0.,
        spread: width,
        color,
    }
}

/// What the ring of a run that is on, or failed, throws under the card.
const fn glow(color: Rgba) -> Layer {
    Layer {
        y: 4.,
        blur: 16.,
        spread: 0.,
        color,
    }
}

const fn soft(color: Rgba) -> Layer {
    Layer {
        y: 1.,
        blur: 2.,
        spread: 0.,
        color,
    }
}

const LIGHT: Colors = Colors {
    tick: hex(0x09441F),
    tick_wash: rgba(0x24BB5E, 0.18),
    waiting_wash: rgba(0xE2A400, 0.22),
    failed_wash: rgba(0xB42318, 0.12),
    running: hex(0x5B9BFF),
    to_come: rgba(0x15110C, 0.1),
    chip_line: rgba(0x053659, 0.12),
    edge: &[ring(1., rgba(0x053659, 0.1)), soft(rgba(0x000000, 0.04))],
    edge_working: &[ring(1.5, hex(0xA9B5EE)), glow(rgba(0x5B6FD8, 0.12))],
    edge_waiting: &[ring(1.5, rgba(0xE2A400, 0.6)), glow(rgba(0xE2A400, 0.12))],
    edge_failed: &[ring(1.5, rgba(0xB42318, 0.45)), glow(rgba(0xB42318, 0.1))],
};

const DARK: Colors = Colors {
    tick: hex(0xA6E6B7),
    tick_wash: rgba(0x45D07B, 0.243),
    waiting_wash: rgba(0xEEB63F, 0.286),
    failed_wash: rgba(0xFF938A, 0.162),
    running: hex(0x82B3FF),
    to_come: rgba(0xF2EDE6, 0.14),
    chip_line: rgba(0xE1EBF5, 0.138),
    edge: &[ring(1., rgba(0xE1EBF5, 0.115)), soft(rgba(0x000000, 0.148))],
    edge_working: &[ring(1.5, hex(0xA9B5EE)), glow(rgba(0x919FF1, 0.168))],
    edge_waiting: &[ring(1.5, rgba(0xEEB63F, 0.78)), glow(rgba(0xEEB63F, 0.156))],
    edge_failed: &[
        ring(1.5, rgba(0xFF938A, 0.608)),
        glow(rgba(0xFF938A, 0.135)),
    ],
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Tokens, over, tests::contrast};

    /// The colours it shares with the tokens are the tokens'.
    #[test]
    fn the_card_waits_and_fails_in_the_colours_of_the_tokens() {
        let bare = |color: Rgba| [color.r, color.g, color.b];
        for dark in [false, true] {
            let (own, t) = (Colors::of(dark), Tokens::of(dark));
            assert_eq!(bare(own.tick_wash), bare(t.success_dot));
            assert_eq!(bare(own.waiting_wash), bare(t.waiting_dot));
            assert_eq!(bare(own.failed_wash), bare(t.error));
            assert_eq!(bare(own.to_come), bare(t.ink));
            assert_eq!(bare(own.chip_line), bare(t.hairline));
            assert_eq!(own.edge[0].color, t.hairline_card);
            assert_eq!(own.edge[1..], *t.shadow_soft);
            for (edge, color) in [
                (own.edge_waiting, t.waiting_dot),
                (own.edge_failed, t.error),
            ] {
                assert!(edge.iter().all(|layer| bare(layer.color) == bare(color)));
            }
        }
        assert_eq!(bare(Colors::of(false).running), bare(crate::AGENT_MARK[3]));
    }

    /// Dark is made of light as the canvas makes it: each colour's washes grow by its own share.
    #[test]
    fn dark_washes_follow_from_the_light_ones() {
        let (light, dark) = (Colors::of(false), Colors::of(true));
        let grow = [
            (light.tick_wash, dark.tick_wash, 1.35),
            (light.waiting_wash, dark.waiting_wash, 1.3),
            (light.failed_wash, dark.failed_wash, 1.35),
            (light.chip_line, dark.chip_line, 1.15),
            (light.edge[0].color, dark.edge[0].color, 1.15),
            (light.edge_working[1].color, dark.edge_working[1].color, 1.4),
            (light.edge_waiting[0].color, dark.edge_waiting[0].color, 1.3),
            (light.edge_waiting[1].color, dark.edge_waiting[1].color, 1.3),
            (light.edge_failed[0].color, dark.edge_failed[0].color, 1.35),
            (light.edge_failed[1].color, dark.edge_failed[1].color, 1.35),
        ];
        for (light, dark, share) in grow {
            assert!(
                (dark.a - light.a * share).abs() < 1e-3,
                "{light:?} {dark:?}"
            );
        }
        assert!((dark.to_come.a - (light.to_come.a * 1.3 + 0.01)).abs() < 1e-3);
    }

    /// A mark is small, so it reads as text does.
    #[test]
    fn the_marks_read_on_their_circles() {
        for dark in [false, true] {
            let (own, t) = (Colors::of(dark), Tokens::of(dark));
            for (sign, wash) in [
                (own.tick, own.tick_wash),
                (t.waiting, own.waiting_wash),
                (t.error, own.failed_wash),
                (t.ink_secondary, t.fill_track),
            ] {
                let ratio = contrast(sign, over(t.card, wash));
                assert!(ratio >= 4.5, "{ratio:.2} in dark {dark}: {sign:?}");
            }
        }
    }
}
