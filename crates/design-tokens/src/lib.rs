//! Sid's design tokens: the look of the design canvas (Astryx: cream and ink, Figtree, rounded
//! rectangles, calm colours), for GPUI views.
//!
//! [`LIGHT`] and [`DARK`] hold each theme's colours and shadows; a view takes the one it is drawn
//! in with [`Tokens::of`]. The corners, motion, focus ring, switch and type are the same in both
//! themes and live in [`radius`], [`motion`], [`focus`], [`switch`] and [`text`]. Neutral is the
//! default: the accents are for links, states and the agent.
//!
//! ```no_run
//! use design_tokens::{Tokens, radius, shadow};
//! use gpui::{div, prelude::*};
//!
//! let dark = false;
//! let t = Tokens::of(dark);
//! let card = div()
//!     .bg(t.card)
//!     .border_1()
//!     .border_color(t.hairline_card)
//!     .rounded(radius::CARD)
//!     .shadow(shadow(t.shadow_soft));
//! ```

pub mod agent;
pub mod brand;
mod chrome;
pub mod file;
pub mod full;
pub mod run;
mod scale;
mod size;
mod themes;

use gpui::{BoxShadow, Pixels, Rgba, point, px};

pub use chrome::{
    Fills, Hue, Space, Tone, pane, plain_frame, popup, rail, space, strip, surface, toolbar,
};
pub use scale::{AGENT_MARK, SID_BLUE, focus, motion, radius, switch, text};
pub use size::{
    chart, command, control, dragged, form, group, highlight, identity, keycap, menu, nav, notice,
    page, progress, prompt, quote, reveal, row, sheet, shot, tile, tint,
};
pub use themes::{DARK, LIGHT};

/// The colours and shadows of one theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    /// Whether these are the dark theme's.
    pub dark: bool,

    /// A card: a group of rows, a sheet, the chosen item of a list.
    pub card: Rgba,
    /// The ground of a page such as Settings, a little warmer than a card.
    pub panel: Rgba,
    /// A tile, or a quiet block of colour.
    pub tile: Rgba,
    /// The window's frame, tinted warm as the canvas tints a space.
    pub frame: Rgba,
    /// The window's frame without a tint.
    pub frame_plain: Rgba,

    /// Text, and the neutral colour of what is chosen.
    pub ink: Rgba,
    pub ink_secondary: Rgba,
    pub ink_icon: Rgba,
    /// Tertiary text, and placeholders.
    pub ink_tertiary: Rgba,
    pub ink_disabled: Rgba,

    /// Between the rows of a card.
    pub hairline_faint: Rgba,
    /// Between two areas, and round a card on a panel.
    pub hairline: Rgba,
    pub hairline_card: Rgba,
    /// Round a field, a menu or a chip.
    pub hairline_control: Rgba,
    pub hairline_strong: Rgba,
    /// The line a card draws just inside its own edge where it stands over the page. The page's
    /// view covers all that the window draws beyond a card's edge, its ring and its shadows among
    /// it, so a white card on a white page would have no boundary at all: this line is drawn in the
    /// cut, where the card is. It is the field's ring, a little stronger than the strongest
    /// hairline.
    pub overlay_edge: Rgba,

    /// Ink laid over a surface: a chip, a hover, the track of a segmented control.
    pub fill_chip: Rgba,
    pub fill_hover: Rgba,
    pub fill_track: Rgba,
    /// Under the pointer, the wash a ghost control takes: a pill button, a chip, a link, an item
    /// of the list of sections.
    pub hover_ghost: Rgba,

    /// The primary button: ink, which turns light in dark.
    pub primary: Rgba,
    pub primary_hover: Rgba,
    /// The primary button while it cannot be pressed yet.
    pub primary_disabled: Rgba,
    /// Text and icons on the primary button and on a chosen chip.
    pub on_primary: Rgba,
    pub switch_off: Rgba,
    pub switch_on: Rgba,
    pub switch_knob: Rgba,
    /// Selected text.
    pub selection: Rgba,

    pub link: Rgba,
    pub link_wash: Rgba,
    pub success: Rgba,
    pub success_dot: Rgba,
    pub success_wash: Rgba,
    /// What waits on the person.
    pub waiting: Rgba,
    pub waiting_dot: Rgba,
    pub waiting_wash: Rgba,
    pub error: Rgba,
    pub error_dot: Rgba,
    pub error_wash: Rgba,
    /// The agent's memory.
    pub memory: Rgba,
    pub memory_wash: Rgba,

    /// Under a card that stands off the page.
    pub shadow_card: &'static [Layer],
    /// Under the chip in front among the spaces, and under the bookmark in front on the bar.
    pub shadow_chip: &'static [Layer],
    /// Under a card on a panel, as Settings' are.
    pub shadow_soft: &'static [Layer],
    /// Round a card on a panel: a hairline ring and the soft shadow, which take no room.
    pub card_edge: &'static [Layer],
    /// Round the chosen item of a list: a hairline ring and its shadow.
    pub chosen_edge: &'static [Layer],
    /// Under the chosen item of a list.
    pub shadow_chosen: &'static [Layer],
    /// Under a switch's knob.
    pub shadow_knob: &'static [Layer],
    /// Under a menu or a popover.
    pub shadow_pop: &'static [Layer],
    /// Under a sheet over the window.
    pub shadow_sheet: &'static [Layer],
    /// Round a menu or a popover: a hairline ring and its deep soft shadow.
    pub pop_edge: &'static [Layer],
    /// Round the card that hangs from the profile button: a hairline ring and the sheet's shadow.
    pub sheet_edge: &'static [Layer],
    /// Round the card of the tab actions: the ring and a still deeper shadow.
    pub dialog_edge: &'static [Layer],
    /// Round the page, a card on the surface under the toolbar: a hairline ring and two soft shadows.
    pub pane_edge: &'static [Layer],
    /// Under what is chosen on the frame: the tab in front among the sidebar's rows, a favourite,
    /// the agent's button when it is open.
    pub row_edge: &'static [Layer],
    /// Under the agent's field and what stands like it: a soft shadow below a hairline round it.
    pub shadow_field: &'static [Layer],
    /// Over the window, under a sheet.
    pub scrim: Rgba,
}

impl Tokens {
    /// The tokens of the theme a view is drawn in.
    pub const fn of(dark: bool) -> Self {
        if dark { DARK } else { LIGHT }
    }
}

/// One layer of a shadow: down by `y`, blurred by `blur`, grown by `spread` all round, in
/// `color`. A ring is a layer grown by a point and not blurred: a hairline that takes no room.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba,
}

/// What GPUI is told for the blur of a canvas shadow. CSS blurs a shadow with a Gaussian whose
/// deviation is half the radius it is given, and GPUI's shader takes the radius as the deviation
/// itself (`shadow_fragment` weighs its samples with `gaussian(y, blur_radius)`): the canvas's
/// number goes in halved. Passed as it stands, a shadow spreads twice as far as the canvas draws it,
/// a grey haze round every popup, and in a panel of its own one that the panel's edge cuts off in
/// a straight line.
pub fn blur_radius(blur: f32) -> Pixels {
    px(blur / 2.)
}

/// A shadow's layers as GPUI draws them: `div().shadow(shadow(t.shadow_card))`.
pub fn shadow(layers: &[Layer]) -> Vec<BoxShadow> {
    layers
        .iter()
        .map(|layer| BoxShadow {
            color: layer.color.into(),
            offset: point(px(0.), px(layer.y)),
            blur_radius: blur_radius(layer.blur),
            spread_radius: px(layer.spread),
        })
        .collect()
}

/// `wash` laid over `ground`, as one colour: what a translucent fill looks like on its ground, for
/// a part that has to cover what is under it and look as the fill does.
pub fn over(ground: Rgba, wash: Rgba) -> Rgba {
    let alpha = wash.a + ground.a * (1. - wash.a);
    if alpha <= 0. {
        return ground;
    }
    let channel = |top: f32, under: f32| (top * wash.a + under * ground.a * (1. - wash.a)) / alpha;
    Rgba {
        r: channel(wash.r, ground.r),
        g: channel(wash.g, ground.g),
        b: channel(wash.b, ground.b),
        a: alpha,
    }
}

#[cfg(test)]
mod overlay_tests;
#[cfg(test)]
mod shadow_tests;
#[cfg(test)]
mod tests;

#[cfg(test)]
mod top_tests;
