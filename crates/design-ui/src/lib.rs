//! Sid's parts in GPUI, drawn from the design tokens alone (`design_tokens`): a page and its
//! sections, cards of rows, switches, buttons, chips, menus, fields, sheets, the list of sections
//! beside a page, and keycaps. A screen puts these together and sets no size, colour, corner or
//! motion of its own, so whatever is drawn with them looks and moves as the design canvas does.
//!
//! The parts move as the canvas's do. A switch's knob slides on the canvas's curve while its
//! track's colour fades; a control's wash comes and goes under the pointer; a chip turns ink when
//! it is chosen; the chosen item of a list lifts onto its card. Each takes its token's time on its
//! token's curve, asks for the frames it needs and no more, and does not move at all once the
//! person has asked for less motion ([`set_reduced_motion`]).
//!
//! Every part is laid out in flex boxes, never in GPUI's default block: see [`Page`] for what a
//! block costs a card whose text wraps.
//!
//! ```no_run
//! use design_tokens::LIGHT;
//! use design_ui::{Card, Row, Switch, Ui};
//! use gpui::prelude::*;
//!
//! let ui = Ui::new(LIGHT, "Figtree");
//! let card = Card::new(ui).row(
//!     Row::new(ui, "Mouse gestures")
//!         .detail("Hold the right mouse button and drag.")
//!         .control(Switch::new(ui, "gestures", true).on_click(|_, _, _| {})),
//! );
//! ```

mod button;
mod check;
mod choice;
mod color;
mod field;
mod glyph;
mod keys;
mod mark;
mod motion;
mod nav;
mod page;
mod reveal;
mod sheet;
mod shot;
mod surface;
mod switch;
#[cfg(test)]
mod tests;
mod tile;

use design_tokens::{Tokens, text};
use gpui::{App, ClickEvent, FontWeight, Hsla, Pixels, SharedString, Svg, Window, prelude::*, svg};

pub use button::{Button, IconButton, LinkPill};
pub use check::{Bars, Checkbox, Progress};
pub use choice::{Chips, Choice, Menu, PressDown};
pub use color::{Dot, Hue, Swatch, TintPad, hue_color};
pub use field::{Block, Field, Labeled, SearchField};
pub use glyph::glyph;
pub use keys::Keycaps;
pub use mark::agent_mark;
pub use motion::{reduced_motion, set_reduced_motion};
pub use nav::{NavItem, NavLabel};
pub use page::{Group, Notice, Page, SectionHead};
pub use reveal::Reveal;
pub use sheet::Sheet;
pub use shot::Shot;
pub use surface::{Card, Detail, LinkLine, Quote, Row, Value};
pub use switch::Switch;
pub use tile::Monogram;

/// What a part is drawn with: the theme's tokens, and the medium weight of the face drawn in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ui {
    pub tk: Tokens,
    pub medium: FontWeight,
}

impl Ui {
    /// The parts of the theme `tk`, in the face `family` (`text::family`).
    pub fn new(tk: Tokens, family: &str) -> Self {
        Self {
            tk,
            medium: text::medium(family),
        }
    }
}

/// What a press does.
pub type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// An icon at `path` in the app's assets, `size` square, in `color`. The parts' own icons are at
/// `ui/…`, which the app serves with [`glyph`].
pub fn icon(path: impl Into<SharedString>, size: Pixels, color: impl Into<Hsla>) -> Svg {
    svg()
        .path(path.into())
        .size(size)
        .flex_none()
        .text_color(color)
}
