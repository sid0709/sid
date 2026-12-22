//! Sizes and spaces, as the canvas lays its parts out: a page and its sections, a card's rows,
//! the controls in them, a group's heading, the list of sections beside a page, a menu, a sheet, a
//! keycap and the notice over a page. The parts in `design-ui` take every size from here.

/// A page: a column of sections at most this wide, in from the window's edges.
pub mod page {
    use gpui::{Pixels, px};

    pub const MAX_WIDTH: Pixels = px(820.);
    pub const PAD_TOP: Pixels = px(28.);
    pub const PAD_X: Pixels = px(40.);
    pub const PAD_BOTTOM: Pixels = px(64.);
    /// From a section's head to its first card, and between its cards.
    pub const GAP: Pixels = px(12.);
    /// Between a section's title and the line under it.
    pub const HEAD_GAP: Pixels = px(4.);
}

/// A row of a card: its words on the left, its controls on the right, a hairline under it.
pub mod row {
    use gpui::{Pixels, px};

    pub const PAD_X: Pixels = px(18.);
    pub const PAD_Y: Pixels = px(14.);
    /// Between the words and the controls.
    pub const GAP: Pixels = px(14.);
    /// Between two controls.
    pub const CONTROL_GAP: Pixels = px(8.);
    /// Between a row's label and its detail.
    pub const TEXT_GAP: Pixels = px(2.);
    /// How far in from the row's edges the wash of a row a search led to lies.
    pub const LIT_INSET_X: Pixels = px(6.);
    pub const LIT_INSET_Y: Pixels = px(4.);
}

/// A card that stays in a corner of the page and asks one thing, as the default-browser card does:
/// a mark on a tile, what it asks and why, a quiet way to say never, and the button.
pub mod prompt {
    use gpui::{Pixels, px};

    pub const WIDTH: Pixels = px(344.);
    /// In from the page's right and bottom edges.
    pub const MARGIN: Pixels = px(16.);
    pub const PAD: Pixels = px(18.);
    /// How round it is, as a number, since the cut of the page behind it takes it.
    pub const RADIUS: f32 = 20.;
    pub const TILE: Pixels = px(40.);
    pub const TILE_RADIUS: Pixels = px(12.);
    pub const MARK: Pixels = px(24.);
    /// Between the tile and the words, and the words' two lines.
    pub const GAP: Pixels = px(12.);
    pub const TEXT_GAP: Pixels = px(4.);
    pub const ACTIONS_TOP: Pixels = px(16.);
    /// The button that closes it, in from its top right.
    pub const CLOSE_INSET: Pixels = px(10.);
}

/// A group of rows under a heading of its own, inside a section.
pub mod group {
    use gpui::{Pixels, px};

    /// Above the group's heading, more than between two cards.
    pub const TOP: Pixels = px(16.);
    /// From the heading to the card.
    pub const GAP: Pixels = px(10.);
    /// Between the heading and the line under it.
    pub const HEAD_GAP: Pixels = px(2.);
    /// The heading's words, in from the card's edge.
    pub const INSET: Pixels = px(2.);
}

/// The controls of a row: a pill button, a chip, a link, a field and a round icon button.
pub mod control {
    use gpui::{Pixels, px};

    pub const BUTTON_HEIGHT: Pixels = px(34.);
    pub const BUTTON_PAD_X: Pixels = px(14.);
    pub const CHIP_HEIGHT: Pixels = px(32.);
    pub const CHIP_PAD_X: Pixels = px(12.);
    pub const CHIP_GAP: Pixels = px(6.);
    /// Chips wrap to more lines past this width.
    pub const CHIPS_MAX_WIDTH: Pixels = px(360.);
    pub const LINK_HEIGHT: Pixels = px(32.);
    pub const LINK_PAD_LEFT: Pixels = px(12.);
    pub const LINK_PAD_RIGHT: Pixels = px(8.);
    pub const LINK_GAP: Pixels = px(6.);
    pub const LINK_CHEVRON: Pixels = px(13.);
    pub const FIELD_HEIGHT: Pixels = px(36.);
    pub const FIELD_PAD_X: Pixels = px(12.);
    pub const ICON_BUTTON: Pixels = px(32.);
    pub const ICON: Pixels = px(15.);
    /// The mark at a row's end that says all is well, as the safety check's.
    pub const STATUS_ICON: Pixels = px(20.);
    /// A box to tick, its corners, and its tick.
    pub const CHECKBOX: Pixels = px(18.);
    pub const CHECKBOX_RADIUS: Pixels = px(5.);
    pub const CHECK: Pixels = px(12.);
    /// Between a field's name, the field, and the hint under it.
    pub const LABEL_GAP: Pixels = px(4.);
    /// What cannot be pressed now, or is turned off, is drawn this faint.
    pub const DISABLED_OPACITY: f32 = 0.45;
}

/// The list of sections beside a page, with its title and its search.
pub mod nav {
    use gpui::{Pixels, px};

    pub const WIDTH: Pixels = px(250.);
    pub const PAD_X: Pixels = px(14.);
    pub const PAD_TOP: Pixels = px(24.);
    pub const PAD_BOTTOM: Pixels = px(24.);
    /// Between two items.
    pub const GAP: Pixels = px(2.);
    /// The title, in from the items' edge, and above the search.
    pub const TITLE_PAD_X: Pixels = px(10.);
    pub const TITLE_PAD_BOTTOM: Pixels = px(12.);
    pub const SEARCH_HEIGHT: Pixels = px(40.);
    pub const SEARCH_PAD_X: Pixels = px(12.);
    pub const SEARCH_GAP: Pixels = px(8.);
    pub const SEARCH_BOTTOM: Pixels = px(10.);
    pub const ITEM_HEIGHT: Pixels = px(38.);
    pub const ITEM_PAD_X: Pixels = px(10.);
    pub const ITEM_GAP: Pixels = px(10.);
    pub const ICON: Pixels = px(16.);
    /// The name of a group of sections, over its items.
    pub const LABEL_PAD_X: Pixels = px(10.);
    pub const LABEL_PAD_TOP: Pixels = px(16.);
    /// The first group's name, closer to the search above it.
    pub const FIRST_LABEL_PAD_TOP: Pixels = px(4.);
    pub const LABEL_PAD_BOTTOM: Pixels = px(6.);
}

/// A menu: its field, and the list that hangs under it.
pub mod menu {
    use gpui::{Pixels, px};

    pub const FIELD_MIN_WIDTH: Pixels = px(160.);
    pub const FIELD_MAX_WIDTH: Pixels = px(280.);
    pub const FIELD_GAP: Pixels = px(10.);
    pub const CHEVRON: Pixels = px(12.);
    /// From the field's bottom to the list's top.
    pub const DROP: Pixels = px(4.);
    pub const LIST_MIN_WIDTH: Pixels = px(200.);
    pub const LIST_MAX_HEIGHT: Pixels = px(320.);
    pub const LIST_PAD: Pixels = px(4.);
    pub const ITEM_HEIGHT: Pixels = px(32.);
    pub const ITEM_PAD_X: Pixels = px(8.);
    pub const ITEM_GAP: Pixels = px(8.);
    pub const CHECK: Pixels = px(14.);
    /// The list keeps this far from the window's edges.
    pub const WINDOW_MARGIN: Pixels = px(8.);
}

/// The small form a popup asks a line or two of text in (a name, an address): a title, a field
/// with its name over it, and the buttons that settle it.
pub mod form {
    use gpui::{Pixels, px};

    /// What the card keeps free at its sides and its foot.
    pub const PAD: Pixels = px(14.);
    /// The title's row stands as high as the button that closes the card, which is 28 across and
    /// 8 in from the card's top, so that the two are level.
    pub const HEAD_TOP: Pixels = px(8.);
    pub const HEAD_HEIGHT: Pixels = px(28.);
    /// How far from the card's end the title stops, for that button: 8 and 28.
    pub const HEAD_END: Pixels = px(36.);
    /// Between the title, the fields and the buttons, and between two fields.
    pub const GAP: Pixels = px(12.);
    /// Between the buttons.
    pub const ACTIONS_GAP: Pixels = px(8.);
}

/// A sheet over a page.
pub mod sheet {
    use gpui::{Pixels, px};

    pub const WIDTH: Pixels = px(420.);
    pub const PAD: Pixels = px(18.);
    pub const GAP: Pixels = px(12.);
    /// The sheet keeps this far from the window's edges.
    pub const MARGIN: Pixels = px(16.);
    pub const ACTIONS_TOP: Pixels = px(4.);
    /// Inside a form of its own in a sheet: between its title, notes, fields and button.
    pub const BLOCK_GAP: Pixels = px(8.);
    pub const ACTIONS_GAP: Pixels = px(8.);
}

/// A key of a shortcut as a keycap: small in a row, large where the keys are recorded.
pub mod keycap {
    use gpui::{Pixels, px};

    pub const SMALL: Pixels = px(24.);
    pub const SMALL_PAD_X: Pixels = px(6.);
    pub const SMALL_GAP: Pixels = px(4.);
    pub const SMALL_TEXT: Pixels = px(12.);
    pub const SMALL_RADIUS: Pixels = px(6.);
    pub const LARGE: Pixels = px(44.);
    pub const LARGE_PAD_X: Pixels = px(12.);
    pub const LARGE_GAP: Pixels = px(8.);
    pub const LARGE_TEXT: Pixels = px(20.);
}

/// What the last change said, over a page.
pub mod notice {
    use gpui::{Pixels, px};

    pub const PAD_X: Pixels = px(14.);
    pub const PAD_Y: Pixels = px(10.);
}

/// The theme's editor: its swatches, and the pad where the tint's colours are placed.
pub mod tint {
    use gpui::{Pixels, px};

    /// The editor's column, under the theme's row.
    pub const BODY_MAX_WIDTH: Pixels = px(320.);
    pub const BODY_GAP: Pixels = px(12.);
    pub const BODY_PAD_X: Pixels = px(16.);
    pub const BODY_PAD_TOP: Pixels = px(4.);
    pub const BODY_PAD_BOTTOM: Pixels = px(24.);
    /// A swatch: the button, and the colour in it.
    pub const SWATCH: Pixels = px(30.);
    pub const SWATCH_FILL: Pixels = px(24.);
    pub const PAD_HEIGHT: Pixels = px(168.);
    pub const PAD_RADIUS: Pixels = px(14.);
    /// A colour's knob on the pad, a little larger while it is the one chosen.
    pub const KNOB: Pixels = px(22.);
    pub const KNOB_CHOSEN: Pixels = px(24.5);
    pub const KNOB_BORDER: Pixels = px(3.);
    /// Knobs keep this far in from the pad's edges.
    pub const KNOB_INSET: Pixels = px(12.);
    pub const ACTIONS_GAP: Pixels = px(14.);
}

/// A chart of counts by day: bars side by side, as tall as their counts.
pub mod chart {
    use gpui::{Pixels, px};

    pub const HEIGHT: Pixels = px(56.);
    pub const GAP: Pixels = px(3.);
    pub const BAR_RADIUS: Pixels = px(2.);
    pub const BAR_MIN: Pixels = px(2.);
    /// A day with nothing counted is drawn this faint.
    pub const EMPTY_OPACITY: f32 = 0.25;
}

/// A bar that fills as something goes on, under a row's words.
pub mod progress {
    use gpui::{Pixels, px};

    pub const HEIGHT: Pixels = px(6.);
    pub const RADIUS: Pixels = px(3.);
    /// From the words above it.
    pub const TOP: Pixels = px(8.);
}

/// The colours a highlight is made in, and the dot that shows one.
pub mod highlight {
    use gpui::{Pixels, Rgba, px};

    use crate::themes::hex;

    pub const YELLOW: Rgba = hex(0xFFD60A);
    pub const GREEN: Rgba = hex(0x34C759);
    pub const BLUE: Rgba = hex(0x409CFF);
    pub const PINK: Rgba = hex(0xFF69B4);
    pub const DOT: Pixels = px(12.);

    /// The colour of the highlight colour named `key`.
    pub fn of(key: &str) -> Rgba {
        match key {
            "green" => GREEN,
            "blue" => BLUE,
            "pink" => PINK,
            _ => YELLOW,
        }
    }
}

/// What names an app at the top of its About page: its icon, then its name, words and version.
pub mod identity {
    use gpui::{Pixels, px};

    pub const ICON: Pixels = px(64.);
    pub const ICON_RADIUS: Pixels = px(13.);
    pub const GAP: Pixels = px(18.);
    pub const PAD_X: Pixels = px(20.);
    pub const PAD_Y: Pixels = px(16.);
}

/// The tile of an app with no picture of its own: its first letter on a colour of its own.
pub mod tile {
    use gpui::{Pixels, px};

    pub const SIZE: Pixels = px(32.);
    pub const RADIUS: Pixels = px(9.);
    pub const SATURATION: f32 = 0.52;
    pub const LIGHTNESS: f32 = 0.46;
}

/// A passage quoted from a page: the bar that sets it off, and the room after the bar.
pub mod quote {
    use gpui::{Pixels, px};

    pub const BAR: Pixels = px(3.);
    pub const PAD: Pixels = px(10.);
}

/// What follows the pointer while a row or a group is dragged to another place: its name on a
/// card this wide.
pub mod dragged {
    use gpui::{Pixels, px};

    pub const WIDTH: Pixels = px(360.);
}

/// A part brought into view by a search: the room kept round it, and how many times the page is
/// scrolled to it before it is left alone.
pub mod reveal {
    use gpui::{Pixels, px};

    pub const ROOM: Pixels = px(14.);
    pub const LOOKS: u8 = 4;
}

/// A picture shown in a row, such as a screen the agent looked at: how round its corners are.
pub mod shot {
    use gpui::{Pixels, px};

    pub const RADIUS: Pixels = px(8.);
}

/// The command bar, the dialog the address opens: a field over what the address can go to, with
/// the keys that move in it at its foot. Its numbers are the canvas's.
pub mod command {
    use gpui::{Pixels, Rgba, px};

    use crate::{Layer, Tokens, themes::hex};

    /// The dialog is this wide where the window leaves the room, keeps `MARGIN` from the window's
    /// sides, and stands `TOP` below the window's top.
    pub const WIDTH: f32 = 640.;
    pub const MARGIN: f32 = 16.;
    pub const TOP: f32 = 96.;
    pub const RADIUS: f32 = 20.;

    /// The field's row: its height, the room at its start and end, between its parts.
    pub const HEAD_HEIGHT: Pixels = px(60.);
    pub const HEAD_PAD_LEFT: Pixels = px(18.);
    pub const HEAD_PAD_RIGHT: Pixels = px(14.);
    pub const HEAD_GAP: Pixels = px(12.);
    /// The magnifier at its start, the field, and the text in it.
    pub const SEARCH_ICON: f32 = 20.;
    pub const FIELD_HEIGHT: Pixels = px(40.);
    pub const FIELD_TEXT: Pixels = px(18.);
    pub const FIELD_LINE: Pixels = px(24.);
    /// The keycap at its end that says Escape closes it.
    pub const KEY_TEXT: Pixels = px(12.);
    pub const KEY_LINE: Pixels = px(20.);
    pub const KEY_PAD_X: Pixels = px(7.);
    pub const KEY_RADIUS: Pixels = px(6.);

    /// The list under the field is as tall as its rows are, at most `LIST_MAX` and at most what
    /// the window leaves under `LIST_ROOM` from its bottom; it keeps this round its rows.
    pub const LIST_MAX: f32 = 440.;
    pub const LIST_ROOM: f32 = 230.;
    pub const LIST_PAD_X: Pixels = px(8.);
    pub const LIST_PAD_TOP: Pixels = px(4.);
    pub const LIST_PAD_BOTTOM: Pixels = px(8.);

    /// A group's name over its rows.
    pub const LABEL_PAD_X: Pixels = px(10.);
    pub const LABEL_PAD_TOP: Pixels = px(12.);
    pub const LABEL_PAD_BOTTOM: Pixels = px(4.);
    pub const LABEL_TEXT: Pixels = px(12.);
    pub const LABEL_LINE: Pixels = px(16.);

    /// A row: its height, what it keeps at its sides, between its parts, its corners; the tile
    /// that holds its icon, and the icon of a tab in it.
    pub const ROW_HEIGHT: Pixels = px(42.);
    pub const ROW_PAD_X: Pixels = px(10.);
    pub const ROW_GAP: Pixels = px(12.);
    pub const ROW_RADIUS: Pixels = px(12.);
    pub const TILE: Pixels = px(28.);
    pub const TILE_RADIUS: Pixels = px(8.);
    pub const TILE_ICON: f32 = 16.;
    pub const FAVICON: Pixels = px(16.);
    pub const FAVICON_RADIUS: Pixels = px(4.);
    /// The words after a row's title, and the hint at its end.
    pub const SUB_TEXT: Pixels = px(13.);
    pub const SUB_GAP: Pixels = px(8.);
    pub const HINT_TEXT: Pixels = px(12.);
    pub const HINT_LINE: Pixels = px(16.);

    /// The foot with the keys: its height, its sides and between its parts.
    pub const FOOT_HEIGHT: Pixels = px(36.);
    pub const FOOT_PAD_X: Pixels = px(18.);
    pub const FOOT_GAP: Pixels = px(18.);

    /// The foot's ground: a cooler white than a panel's in the light theme, the panel's in the
    /// dark.
    pub fn foot(tokens: &Tokens) -> Rgba {
        if tokens.dark {
            tokens.panel
        } else {
            hex(0xFBFAF8)
        }
    }

    /// The ring and the shadows round the dialog: a sheet's, the deepest of them blurred over 48.
    pub fn edge(tokens: &Tokens) -> [Layer; 3] {
        let sheet = tokens.sheet_edge;
        [
            sheet[0],
            sheet[1],
            Layer {
                blur: 48.,
                ..sheet[2]
            },
        ]
    }

    /// The wash of a keycap, a little fainter than a hairline.
    pub fn keycap(tokens: &Tokens) -> Rgba {
        Rgba {
            a: tokens.hairline.a * 5. / 8.,
            ..tokens.hairline
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::{DARK, LIGHT};

        #[test]
        fn the_dialog_keeps_a_sheets_ring_and_shadows_with_a_wider_blur() {
            for tokens in [LIGHT, DARK] {
                let edge = edge(&tokens);
                assert_eq!(edge[0], tokens.sheet_edge[0]);
                assert_eq!(edge[1], tokens.sheet_edge[1]);
                assert_eq!(edge[2].color, tokens.sheet_edge[2].color);
                assert_eq!((edge[2].y, edge[2].blur), (16., 48.));
            }
        }

        #[test]
        fn a_keycap_is_five_hundredths_in_the_light_theme() {
            assert!((keycap(&LIGHT).a - 0.05).abs() < 1e-6);
            assert!((keycap(&DARK).a - 0.0575).abs() < 1e-4);
        }
    }
}
