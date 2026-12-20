//! Where a toolbar menu's card stands on the screen, and the panel round it.
//!
//! A menu hangs under its button. Where the screen leaves less room under the button than the menu
//! is tall, it stands as high up as it must to show all of it, over the toolbar and over its button
//! if need be, as the menus of the system and of Chrome do. It is cut off and scrolls only where it
//! is taller than all the room the screen leaves. The panel round the card, which holds the card's
//! shadow, stays inside that room too: the system moves a window that reaches under the Dock or
//! above the menu bar, and the card would not stand where it was put.

use design_tokens::popup as measure;

use crate::chrome::popup::Popup;

/// The room above, beside and under the card for the shadow the panel draws round it. Above is
/// only the gap to the menu's button: the panel stays under the toolbar and never covers a button
/// unless the menu stands higher than its button. The canvas's shadows (`0 16px 40px` at most)
/// reach 40 points to the sides and 56 below: where the panel's edge cuts a shadow off, a line
/// shows, so the rooms are the canvas's reach and a little more.
pub(super) const ABOVE: f32 = measure::GAP;
pub(super) const SIDE: f32 = 44.;
pub(super) const BELOW: f32 = 64.;
/// How near the top and the bottom of the screen's free part the card's own edge may come.
const MARGIN: f32 = 16.;
/// How near the sides of the screen's free part the card's own edge may come.
const EDGE: f32 = 8.;
/// The least height a menu is given where the screen leaves less: it scrolls.
const LEAST_ROOM: f32 = 160.;

/// What a screen leaves free for windows, in AppKit's points (from the bottom left of the primary
/// screen): its visible part, without the menu bar and the Dock.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Screen {
    pub(super) left: f64,
    pub(super) right: f64,
    pub(super) bottom: f64,
    pub(super) top: f64,
}

impl Screen {
    fn rounded(self) -> Self {
        Self {
            left: self.left.round(),
            right: self.right.round(),
            bottom: self.bottom.round(),
            top: self.top.round(),
        }
    }

    /// The tallest card the screen has room for. A menu taller than this scrolls.
    fn room(self) -> f64 {
        (self.top - self.bottom - 2. * f64::from(MARGIN)).max(f64::from(LEAST_ROOM))
    }
}

/// What a browser window asks its panel to show, and where.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Request {
    pub(super) popup: Popup,
    /// The card's width.
    pub(super) width: f32,
    /// The card's top left corner on the screen when the screen leaves it all the room it wants:
    /// right under its button, in AppKit's points.
    left: f64,
    top: f64,
    /// What the screen the button is on leaves free.
    screen: Screen,
}

impl Request {
    pub(super) fn new(popup: Popup, width: f32, left: f64, top: f64, screen: Screen) -> Self {
        Self {
            popup,
            width,
            left: left.round(),
            top: top.round(),
            screen: screen.rounded(),
        }
    }

    /// The most height the card may take before it scrolls: all the screen's free part but the
    /// margins at its top and its bottom.
    pub(super) fn room(&self) -> f32 {
        self.screen.room() as f32
    }

    /// Where the panel goes for a card `height` high, and so where the card stands: under its
    /// button if the screen leaves it room there, and else as high as it must to end above the
    /// Dock. Never above the menu bar, and never past the screen's sides. The panel is as big as
    /// the card and its shadow, less what would reach out of the screen's free part.
    pub(super) fn spot(&self, height: f32) -> Spot {
        let screen = self.screen;
        let (margin, edge) = (f64::from(MARGIN), f64::from(EDGE));
        let (width, height) = (f64::from(self.width), f64::from(height).min(screen.room()));
        let top = self
            .top
            .max(screen.bottom + margin + height)
            .min(screen.top - margin);
        let left = self
            .left
            .min(screen.right - edge - width)
            .max(screen.left + edge);
        let side = f64::from(SIDE);
        let panel_top = top + f64::from(ABOVE);
        let panel_bottom = (top - height - f64::from(BELOW)).max(screen.bottom);
        Spot {
            left: left - side,
            top: panel_top,
            width: width + 2. * side,
            height: panel_top - panel_bottom,
        }
    }
}

/// Where a panel is put on the screen, in AppKit's points.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Spot {
    pub(super) left: f64,
    /// The panel's top edge, which is [`ABOVE`] over the card's.
    pub(super) top: f64,
    pub(super) width: f64,
    pub(super) height: f64,
}

#[cfg(test)]
mod tests;
