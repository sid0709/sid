//! The agent's panel beside the page, as the canvas draws it: a white card, its header with the
//! mark, the row of its tools, the conversation, and the composer at its foot.

use gpui::{Pixels, Rgba, px};

use crate::themes::rgba;

/// The card's width at most.
pub const WIDTH: Pixels = px(400.);
pub const RADIUS: Pixels = px(16.);
/// The room the box of the card keeps round it: the window's margin on one side, the gap to the
/// page on the other, and above and below the room its shadow is drawn in, for the box that
/// slides in to cut nothing of it off.
pub const ROOM: Pixels = px(8.);
/// The header: the mark, the name with what the agent sees under it, and the buttons.
pub const HEADER_HEIGHT: Pixels = px(52.);
pub const HEADER_PAD_LEFT: Pixels = px(14.);
pub const HEADER_PAD_RIGHT: Pixels = px(8.);
pub const HEADER_GAP: Pixels = px(10.);
pub const MARK: Pixels = px(28.);
pub const BUTTON: Pixels = px(32.);
pub const BUTTON_RADIUS: Pixels = px(9.);
/// The row of the tools under the header, the tool that is shown underlined.
pub const TABS_HEIGHT: Pixels = px(40.);
pub const TABS_PAD: Pixels = px(8.);
pub const TABS_GAP: Pixels = px(2.);
pub const TAB_UNDERLINE: Pixels = px(2.);
/// The room the conversation keeps round its messages, and between them.
pub const FLOW_PAD_X: Pixels = px(14.);
pub const FLOW_PAD_TOP: Pixels = px(16.);
pub const FLOW_PAD_BOTTOM: Pixels = px(12.);
pub const FLOW_GAP: Pixels = px(14.);
/// What the person says: a bubble at the right, at most this much of the width.
pub const BUBBLE_RADIUS: Pixels = px(18.);
pub const BUBBLE_MAX: f32 = 0.88;
/// What the agent says: its mark at the start of a line, then the words.
pub const REPLY_MARK: Pixels = px(22.);
pub const REPLY_GAP: Pixels = px(10.);
/// The composer at the foot: the field with the button that sends in it, and under it one line of
/// how the agent works.
pub const COMPOSER_PAD_TOP: Pixels = px(8.);
pub const COMPOSER_PAD_X: Pixels = px(12.);
pub const COMPOSER_PAD_BOTTOM: Pixels = px(12.);
pub const COMPOSER_GAP: Pixels = px(6.);
pub const INPUT_MIN_HEIGHT: Pixels = px(52.);
pub const INPUT_RADIUS: Pixels = px(28.);
pub const INPUT_PAD_LEFT: Pixels = px(16.);
pub const INPUT_PAD_OTHER: Pixels = px(6.);
pub const SEND: Pixels = px(38.);

/// The line round the field, which takes no room, while the field does not have the keyboard.
pub const fn input_line(dark: bool) -> Rgba {
    if dark {
        rgba(0xE1EBF5, 0.138)
    } else {
        rgba(0x053659, 0.12)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::Colors;

    /// The canvas has one line round what stands on a card: the field, and a chip of a run's card.
    #[test]
    fn the_line_round_the_field_is_that_of_a_chip() {
        for dark in [false, true] {
            assert_eq!(input_line(dark), Colors::of(dark).chip_line);
        }
    }
}
