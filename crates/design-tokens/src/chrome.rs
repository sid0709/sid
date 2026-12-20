//! The browser's window as the canvas draws it: the frame a space gives it, the surface that
//! carries the toolbar and the page, and the sizes of the strip of tabs, the toolbar and the page.

use gpui::Rgba;

use crate::themes::{hex, rgba};

/// A space: the colour the window's frame takes while it is in front, and its ink, which marks
/// the space where it is named.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    pub frame: Rgba,
    pub ink: Rgba,
}

const fn space_of(frame: u32, ink: u32) -> Space {
    Space {
        frame: hex(frame),
        ink: hex(ink),
    }
}

/// The spaces of the canvas, in their order: warm, blue, green, rose, violet. A window with more
/// goes round again.
const LIGHT_SPACES: [Space; 5] = [
    space_of(0xF3E8D2, 0x9A6A00),
    space_of(0xE1E5F3, 0x4A5BA8),
    space_of(0xE4E8D6, 0x56682A),
    space_of(0xF3E3E9, 0xA3134B),
    space_of(0xE9E4F4, 0x5B3FC4),
];

/// The same spaces in the dark theme: a frame that is almost black with a trace of the colour,
/// and an ink that is lit.
const DARK_SPACES: [Space; 5] = [
    space_of(0x1E1A16, 0xE6BC5A),
    space_of(0x181B23, 0xA3B0F5),
    space_of(0x1A1D17, 0xB6C985),
    space_of(0x221A1E, 0xF07CA9),
    space_of(0x1D1A25, 0xB9A6FF),
];

/// The space at `index` in the theme a view is drawn in.
pub fn space(dark: bool, index: usize) -> Space {
    let spaces = if dark { DARK_SPACES } else { LIGHT_SPACES };
    spaces[index % spaces.len()]
}

/// The frame a window has when nothing tints it: plain, not the colour of a space.
pub fn plain_frame(dark: bool) -> Rgba {
    crate::Tokens::of(dark).frame_plain
}

/// The surface under the toolbar, the bars and the page: the frame mixed toward white, by .62 in
/// the light theme and .075 in the dark one, each channel on its own and rounded to a whole value,
/// as the canvas mixes it.
pub fn surface(frame: Rgba, dark: bool) -> Rgba {
    let k = if dark { 0.075 } else { 0.62 };
    let mix = |channel: f32| {
        let value = (channel * 255.).round();
        (value + (255. - value) * k).round() / 255.
    };
    Rgba {
        r: mix(frame.r),
        g: mix(frame.g),
        b: mix(frame.b),
        a: 1.,
    }
}

/// The strip of tabs across the top, and what is in it.
pub mod strip {
    use gpui::{Pixels, px};

    /// From the top of the window to the toolbar (the canvas's `header`): 4 px of the frame above
    /// the row where the window's buttons, the tabs and the controls beside them sit.
    pub const HEIGHT: Pixels = px(50.);
    /// The frame left above the row.
    pub const PAD_TOP: Pixels = px(4.);
    /// A tab stands on the strip's bottom edge and is this tall.
    pub const TAB_HEIGHT: Pixels = px(40.);
    /// The active tab's top corners (and the curve at each foot, which has the same radius).
    pub const TAB_RADIUS: Pixels = px(7.);
    /// The curve that joins the active tab to the surface under the strip, on each side.
    pub const FLARE: Pixels = px(7.);
    pub const TAB_MIN_WIDTH: Pixels = px(120.);
    pub const TAB_MAX_WIDTH: Pixels = px(216.);
    /// A favourite, which shows only its icon.
    pub const FAVORITE_WIDTH: Pixels = px(42.);
    /// Between two tabs.
    pub const TAB_GAP: Pixels = px(2.);
    /// The icon of a tab, and how far it is in from the tab's edge.
    pub const TAB_ICON: Pixels = px(16.);
    pub const TAB_PAD_LEFT: Pixels = px(12.);
    /// The wash behind a tab the pointer is over, in from the tab's edges.
    pub const WASH_INSET_X: Pixels = px(3.);
    pub const WASH_INSET_TOP: Pixels = px(4.);
    pub const WASH_INSET_BOTTOM: Pixels = px(6.);
    pub const WASH_RADIUS: Pixels = px(6.);
    /// The tick between two tabs: how far from the tab's top and bottom it starts and ends.
    pub const TICK_TOP: Pixels = px(12.);
    pub const TICK_BOTTOM: Pixels = px(14.);
    /// The close button of a tab, and where it stands: this far from the tab's end and top.
    pub const CLOSE: Pixels = px(20.);
    pub const CLOSE_RADIUS: Pixels = px(4.);
    pub const CLOSE_END: Pixels = px(8.);
    pub const CLOSE_TOP: Pixels = px(9.);
    /// While the pointer is over a tab its title may run under the ×, which hover cannot make room
    /// for: a veil of the tab's own colour lies behind the ×, with this fade to its left.
    pub const CLOSE_FADE: Pixels = px(14.);
    /// A group's label over its tabs, and the line under them. The label carries a folder (14 px)
    /// before the name.
    pub const LABEL_HEIGHT: Pixels = px(26.);
    pub const LABEL_RADIUS: Pixels = px(6.);
    pub const LABEL_FOLDER: f32 = 14.;
    pub const GROUP_LINE: Pixels = px(2.);
    /// The button that opens the tab actions, and the one that opens a new tab.
    pub const ACTIONS_BUTTON: Pixels = px(30.);
    pub const ACTIONS_RADIUS: Pixels = px(9.);
    pub const NEW_TAB_RADIUS: Pixels = px(6.);
    /// The spaces: the tray they stand in, and a chip (or the button that adds one) in it.
    pub const SPACES_RADIUS: Pixels = px(8.);
    pub const SPACE_RADIUS: Pixels = px(6.);
}

/// The row of buttons and the address under the strip, or beside the sidebar.
pub mod toolbar {
    use gpui::{Pixels, px};

    pub const HEIGHT: Pixels = px(48.);
    /// A button, and its corners: the buttons at the row's end have 10, the ones that go back, on
    /// and again have 8, and what stands inside the address (the star, the link, the agent's chip)
    /// has the address's corners less the 4 it stands in from its edge: 6.
    pub const BUTTON: Pixels = px(32.);
    pub const BUTTON_RADIUS: Pixels = px(10.);
    pub const NAV_RADIUS: Pixels = px(8.);
    pub const INNER_BUTTON: Pixels = px(28.);
    pub const INNER_RADIUS: Pixels = px(6.);
    /// The address is a field this tall with squarer corners than a pill.
    pub const ADDRESS_HEIGHT: Pixels = px(36.);
    pub const ADDRESS_RADIUS: Pixels = px(10.);
    /// The agent's chip inside the address, before the star, with the tabs along the top: as tall
    /// as the star, 4 before its mark (20 across), 6 between the mark and the word, 10 after it,
    /// and the word 12 on 16 in the weight of a label.
    pub const CHIP_HEIGHT: Pixels = INNER_BUTTON;
    pub const CHIP_RADIUS: Pixels = INNER_RADIUS;
    pub const CHIP_PAD_LEFT: Pixels = px(4.);
    pub const CHIP_PAD_RIGHT: Pixels = px(10.);
    pub const CHIP_GAP: Pixels = px(6.);
    pub const CHIP_MARK: Pixels = px(20.);
    pub const CHIP_TEXT: Pixels = px(12.);
    pub const CHIP_LINE: Pixels = px(16.);
    /// The chip stands this far before the star, as the star does before the link.
    pub const CHIP_BEFORE_STAR: Pixels = px(2.);
    /// Between buttons.
    pub const GAP: Pixels = px(4.);
}

/// The agent's panel beside the page, as the canvas draws it: a white card, its header with the
/// mark, the row of its tools, the conversation, and the composer at its foot.
pub mod agent {
    use gpui::{Pixels, px};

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
    /// The composer at the foot: a pill with the field and the button that sends, and under it a
    /// line of what the agent sees.
    pub const COMPOSER_PAD_TOP: Pixels = px(8.);
    pub const COMPOSER_PAD_X: Pixels = px(12.);
    pub const COMPOSER_PAD_BOTTOM: Pixels = px(12.);
    pub const COMPOSER_GAP: Pixels = px(6.);
    pub const INPUT_MIN_HEIGHT: Pixels = px(52.);
    pub const INPUT_RADIUS: Pixels = px(28.);
    pub const INPUT_PAD_LEFT: Pixels = px(16.);
    pub const INPUT_PAD_OTHER: Pixels = px(6.);
    pub const SEND: Pixels = px(38.);
}

/// The Full Agent, as the canvas draws it: the day's rail at the left, the agent's panel at the
/// right, and between them the header, the wires over the page, the page and the missions under it.
pub mod full {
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
}

/// The popups and menus of the browser, as the canvas draws its menus (`.pop` of the Browser board): a
/// white card on a hairline ring and a deep soft shadow, rows 34 high with the icon in a column of
/// 16, a hairline between groups, and no tip pointing at the button.
pub mod popup {
    use gpui::{Pixels, px};

    /// What a menu keeps free round its rows.
    pub const PAD: Pixels = px(6.);
    /// From the button to the menu under it.
    pub const GAP: f32 = 6.;
    /// A row: its height, what it keeps free at its sides, the space between its parts, its corners.
    pub const ROW_HEIGHT: Pixels = px(34.);
    pub const ROW_PAD_X: Pixels = px(10.);
    pub const ROW_GAP: Pixels = px(10.);
    pub const ROW_RADIUS: Pixels = px(8.);
    /// The column of a row's icon, and the icon in it.
    pub const ICON_COLUMN: Pixels = px(16.);
    pub const ICON: f32 = 15.;
    /// The title over a menu's rows, and a group's head.
    pub const TITLE_PAD_X: Pixels = px(10.);
    pub const TITLE_PAD_Y: Pixels = px(6.);
    /// The hairline between groups.
    pub const SEPARATOR_MARGIN_X: Pixels = px(8.);
    pub const SEPARATOR_MARGIN_Y: Pixels = px(4.);
    /// The corners of a menu of a pointer's place, of the browser's menus and dialogs, and of the card
    /// of the profile.
    pub const MENU_RADIUS: f32 = 14.;
    pub const BROWSER_RADIUS: f32 = 16.;
    pub const PROFILE_RADIUS: f32 = 20.;
    /// The corners of the panels the toolbar's buttons open: the extensions, the downloads, the
    /// bookmarks.
    pub const PANEL_RADIUS: f32 = 18.;
    /// Their widths: a list, the browser menu, a submenu, a dialog, the profile's card, a panel of
    /// the toolbar, and the bookmarks and the tab actions, which are the widest.
    pub const MENU_WIDTH: f32 = 240.;
    pub const BROWSER_WIDTH: f32 = 288.;
    pub const SUBMENU_WIDTH: f32 = 276.;
    pub const DIALOG_WIDTH: f32 = 320.;
    pub const PROFILE_WIDTH: f32 = 328.;
    pub const PANEL_WIDTH: f32 = 340.;
    pub const WIDE_WIDTH: f32 = 384.;
    /// The tab actions: the card has the profile's corners and at most this height.
    pub const TABS_MAX_HEIGHT: f32 = 620.;
    /// How long a menu takes to arrive, which is its opacity from nothing.
    pub const ENTER_MS: u64 = 180;
}

/// The sidebar of vertical tabs, on the window's frame: the navigation and the address, the
/// favourites as tiles, the space and its tabs, the agent, and the spaces at the foot.
pub mod rail {
    use gpui::{Pixels, px};

    pub const WIDTH: Pixels = px(260.);
    /// What it keeps free round what it holds: more at the left, where the page is not, and less at
    /// the right, where the list's scrollbar is.
    pub const PAD_LEFT: Pixels = px(12.);
    pub const PAD_RIGHT: Pixels = px(6.);
    pub const PAD_Y: Pixels = px(8.);
    /// Between the parts of it, from its first row to the foot.
    pub const GAP: Pixels = px(10.);
    /// A favourite, four to a line.
    pub const FAVORITE_HEIGHT: Pixels = px(44.);
    pub const FAVORITE_RADIUS: Pixels = px(12.);
    pub const FAVORITE_GAP: Pixels = px(8.);
    /// A tab, a folder and the row that opens a tab; the room between two rows; how far in a row's
    /// icon is, and how much farther the tabs of a folder are.
    pub const ROW_HEIGHT: Pixels = px(36.);
    pub const ROW_RADIUS: Pixels = px(10.);
    pub const ROW_GAP: Pixels = px(2.);
    pub const ROW_INSET: Pixels = px(10.);
    pub const KID_INDENT: Pixels = px(24.);
    /// The room a row keeps at its end for the close button, and the button.
    pub const CLOSE_ROOM: Pixels = px(34.);
    pub const CLOSE: Pixels = px(24.);
    pub const CLOSE_RADIUS: Pixels = px(7.);
    /// The row with the space's name.
    pub const SPACE_HEIGHT: Pixels = px(32.);
    /// The agent's button, and the card of what plays.
    pub const CARD_HEIGHT: Pixels = px(44.);
    pub const CARD_RADIUS: Pixels = px(12.);
    /// The row at the foot, and its buttons.
    pub const FOOT_HEIGHT: Pixels = px(36.);
    pub const FOOT_BUTTON: Pixels = px(32.);
    pub const FOOT_RADIUS: Pixels = px(9.);
}

/// The page, a card on the surface.
pub mod pane {
    use gpui::{Pixels, px};

    pub const RADIUS: Pixels = px(16.);
    /// The surface left round the page where nothing sits beside it.
    pub const INSET: Pixels = px(8.);
}

/// What the chrome lays over the frame and the surface: the hover of a button, the field of the
/// address, the wash under the pointer's tab. Light lays the ink (`#15110C`) at the alpha the
/// canvas names, or white; dark lays the pale cream at 1.3 times the alpha and .01 more, and white
/// at .14 times.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fills {
    /// Under the pointer on a ghost button: back, reload, the icons of the toolbar.
    pub ghost: Rgba,
    /// The field of the address, and the agent's button at rest.
    pub field: Rgba,
    /// The field of the address under the pointer.
    pub field_hover: Rgba,
    /// Behind the spaces' chips.
    pub group: Rgba,
    /// The button of the tab actions at rest, under the pointer, and while its menu is open.
    pub actions: Rgba,
    pub actions_hover: Rgba,
    pub actions_open: Rgba,
    /// The wash inside a tab under the pointer.
    pub tab_wash: Rgba,
    /// The tick between two tabs.
    pub tab_tick: Rgba,
    /// The line between two groups of the strip or of the toolbar.
    pub divider: Rgba,
    pub divider_toolbar: Rgba,
    /// A bookmark of the bar under the pointer.
    pub bookmark_hover: Rgba,
    /// The line that shows where a dragged tab lands.
    pub drop_line: Rgba,
    /// The count on a group's label while the group is folded.
    pub group_count: Rgba,
    /// A pill laid on the ground: the buttons of the header of the Full Agent.
    pub wash: Rgba,
    /// A favourite of the sidebar at rest and under the pointer.
    pub tile: Rgba,
    pub tile_hover: Rgba,
    /// Under the pointer on a button that is a little bluer than the ink: the × of a tab's row.
    pub ghost_cool: Rgba,
}

const fn ink_fill(dark: bool, alpha: f32) -> Rgba {
    if dark {
        rgba(
            0xF2EDE6,
            ((alpha * 1.3 + 0.01) * 1000. + 0.01).round() / 1000.,
        )
    } else {
        rgba(0x15110C, alpha)
    }
}

const fn white_fill(dark: bool, alpha: f32) -> Rgba {
    if dark {
        rgba(0xFFFFFF, ((alpha * 0.14) * 1000. + 0.01).round() / 1000.)
    } else {
        rgba(0xFFFFFF, alpha)
    }
}

impl Fills {
    pub const fn of(dark: bool) -> Self {
        Self {
            ghost: ink_fill(dark, 0.07),
            field: ink_fill(dark, 0.055),
            field_hover: if dark {
                rgba(0x272420, 0.88)
            } else {
                rgba(0xFFFFFF, 0.88)
            },
            group: ink_fill(dark, 0.07),
            actions: ink_fill(dark, 0.06),
            actions_hover: ink_fill(dark, 0.1),
            actions_open: ink_fill(dark, 0.12),
            tab_wash: white_fill(dark, 0.55),
            tab_tick: ink_fill(dark, 0.17),
            divider: ink_fill(dark, 0.13),
            divider_toolbar: ink_fill(dark, 0.14),
            bookmark_hover: white_fill(dark, 0.62),
            drop_line: if dark {
                rgba(0xF2EDE6, 1.)
            } else {
                rgba(0x15110C, 1.)
            },
            group_count: white_fill(dark, 0.7),
            wash: white_fill(dark, 0.6),
            tile: white_fill(dark, 0.45),
            tile_hover: white_fill(dark, 0.8),
            ghost_cool: if dark {
                rgba(0xE1EBF5, 0.069)
            } else {
                rgba(0x053659, 0.06)
            },
        }
    }
}

/// The colour a group of tabs, or a container, is drawn in: its tray (the chip's ground), its ink
/// (the name on the chip), and its icon (the dot of a container, and the line under the tabs).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone {
    pub tray: Rgba,
    pub ink: Rgba,
    pub icon: Rgba,
}

/// The hues a group can have: the canvas draws green, blue, yellow and orange; the rest follow
/// them, a tray of the hue at about .13, its dark shade as ink, and the hue itself as icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hue {
    Blue,
    Red,
    Yellow,
    Green,
    Pink,
    Purple,
    Cyan,
    Grey,
}

impl Hue {
    pub const fn tone(self, dark: bool) -> Tone {
        // (tray colour and alpha, light ink, light icon, dark ink, dark icon)
        let (tray, alpha, ink, icon, dark_ink, dark_icon) = match self {
            Hue::Blue => (0x0171E3, 0.12, 0x042F97, 0x0064E0, 0xA9C6FF, 0x7FB2FF),
            Hue::Red => (0xE5484D, 0.13, 0x6B1A15, 0xB42318, 0xFFA39B, 0xFF7478),
            Hue::Yellow => (0xE2A400, 0.2, 0x753F07, 0x9A6A00, 0xF3CA7C, 0xEEB63F),
            Hue::Green => (0x24BB5E, 0.15, 0x09441F, 0x0D8626, 0x8FDBA6, 0x45D07B),
            Hue::Pink => (0xC2185B, 0.12, 0x6E0C37, 0xC2185B, 0xF59CC1, 0xF07CA9),
            Hue::Purple => (0x7952FF, 0.12, 0x3B1FA8, 0x7952FF, 0xC3B1FF, 0xAA91FF),
            Hue::Cyan => (0x08857F, 0.14, 0x054B47, 0x08857F, 0x6FD6CF, 0x4CC2BB),
            Hue::Grey => (0x445564, 0.12, 0x2B3640, 0x5C6B79, 0xB6BFC8, 0x8E99A5),
        };
        if dark {
            Tone {
                tray: rgba(dark_icon, 0.2),
                ink: hex(dark_ink),
                icon: hex(dark_icon),
            }
        } else {
            Tone {
                tray: rgba(tray, alpha),
                ink: hex(ink),
                icon: hex(icon),
            }
        }
    }
}
