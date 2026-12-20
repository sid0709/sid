pub(crate) mod bookmarks;
pub(crate) mod flip;
pub(crate) mod motion;
pub(crate) mod name_field;
pub(crate) mod popup;
pub(crate) mod rings;
pub(crate) mod tabs;
pub(crate) mod workspace_mark;

use std::time::{Duration, Instant};

use gpui::{BoxShadow, Div, Stateful, div, point, prelude::*, px, rgb, rgba};

use crate::{
    app::WindowProfile,
    icons::icon,
    lively::{DARK, LIGHT, Palette},
};

pub(crate) const GUTTER: f32 = 8.;
pub(crate) const TABS_WIDTH: f32 = 260.;
/// The sidebar with only its icons: a column of tiles, each `COLLAPSED_WIDTH - 2 * RAIL_PAD` wide.
pub(crate) const COLLAPSED_WIDTH: f32 = 52.;
/// The room between the sidebar's edge and what is in it, in every state it has.
pub(crate) const RAIL_PAD: f32 = 8.;
pub(crate) const PRIVATE_BADGE_WIDTH: f32 = 26.;
/// The workspace that is always there, before the ones a person makes.
pub(crate) const MAIN_WORKSPACE: &str = "Main";

/// About how wide `text` is drawn at `size`: Latin letters, digits and punctuation take about .55
/// of it, Korean and other wide scripts nearly all of it. It is for parts of the chrome whose room
/// is decided before they are drawn, and it is a little generous.
pub(crate) fn text_width(text: &str, size: f32) -> f32 {
    text.chars()
        .map(|letter| size * if letter.is_ascii() { 0.554 } else { 0.96 })
        .sum()
}

/// The glyph the canvas draws a space with: a sun, shapes, a plane, and a dot for the rest, which
/// is `None` here because it is drawn as a circle of the space's ink.
pub(crate) fn space_glyph(index: usize) -> Option<&'static str> {
    match index % 5 {
        0 => Some("space-sun"),
        1 => Some("space-shapes"),
        2 => Some("space-plane"),
        _ => None,
    }
}

/// The ink of a space in the theme a window is drawn in, which marks the space where it is named.
pub(crate) fn space_ink(index: usize, dark: bool) -> u32 {
    plain(design_tokens::space(dark, index).ink)
}

pub(crate) fn palette(light: bool) -> Palette {
    if light { LIGHT } else { DARK }
}

/// A color of the tokens as the plain number the palette holds.
pub(crate) fn plain(color: gpui::Rgba) -> u32 {
    let channel = |value: f32| (value * 255.).round() as u32;
    (channel(color.r) << 16) | (channel(color.g) << 8) | channel(color.b)
}

/// The colors of a window in the workspace `workspace`: its frame is the space's, and the plane
/// under the toolbar and the page is the frame mixed toward white.
pub(crate) fn in_space(mut palette: Palette, workspace: usize) -> Palette {
    palette.canvas = plain(design_tokens::space(palette.dark, workspace).frame);
    with_surf(palette)
}

/// The palette with the plane under its toolbar and page made from its frame. A frame that is dark
/// (a private window's, in whatever theme) has the plane of the dark theme, a pale one the light's.
pub(crate) fn with_surf(mut palette: Palette) -> Palette {
    let frame = gpui::rgb(palette.canvas);
    let dark_frame = (frame.r + frame.g + frame.b) / 3. < 0.35;
    palette.surf = plain(design_tokens::surface(frame, dark_frame));
    palette
}

pub(crate) fn private_badge(kind: WindowProfile, palette: Palette) -> Stateful<Div> {
    let (glyph, help) = if matches!(kind, WindowProfile::Guest) {
        (
            "guest-fill",
            "Guest: no profile's sign-ins, history or bookmarks are here, and nothing this window visits is kept",
        )
    } else {
        (
            "eye-off-fill",
            "Incognito: nothing this window visits is kept, and its cookies go when it closes",
        )
    };
    div()
        .id("private-window-badge")
        .w(px(PRIVATE_BADGE_WIDTH))
        .h(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgb(palette.surface))
        .child(icon(glyph, 12., palette.ink))
        .tooltip(crate::sidebar::composer::tip(help, palette))
}

pub(crate) fn accent(palette: Palette) -> u32 {
    palette.accent.unwrap_or(if palette.dark {
        0x8faaff
    } else {
        crate::lively::ACCENT
    })
}

pub(crate) fn shadow(y: f32, blur: f32, color: u32) -> BoxShadow {
    BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
    }
}

/// A strip of the chrome, `width` wide, that moves the window when it is dragged.
pub(crate) fn drag_region(width: f32) -> Div {
    drag_handle().w(px(width)).h_full().flex_none()
}

/// An empty part of the chrome that moves the window when it is dragged, as a title bar does; see
/// `window::drag`.
pub(crate) fn drag_handle() -> Div {
    crate::window::drag::handle()
}

/// A handle that lies under a part of the chrome, as big as it, so that what the part leaves empty
/// moves the window; what is pressed for itself over it keeps its presses ([`KeepsPress`]). See
/// `window::drag`.
pub(crate) fn drag_under() -> Div {
    crate::window::drag::under()
}

pub(crate) use crate::window::drag::KeepsPress;

pub(crate) fn window_inset(window: &gpui::Window) -> f32 {
    if cfg!(target_os = "macos") && !window.is_fullscreen() {
        78.
    } else {
        0.
    }
}

/// What the sidebar of vertical tabs is: gone, narrow or wide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RailMode {
    /// Taken away, so that the page has the whole width. The horizontal strip has no sidebar, and
    /// counts as this too.
    Hidden,
    /// Only icons, under a toolbar that runs the width of the window. Hovering it opens the wide
    /// sidebar over the page, which does not move.
    Collapsed,
    /// Wide, from the top of the window, with the toolbar beside it.
    Expanded,
}

impl RailMode {
    pub(crate) fn of(profile: &browser_core::Profile, horizontal: bool) -> Self {
        if horizontal || profile.hide_tabs {
            Self::Hidden
        } else if profile.collapse_tabs {
            Self::Collapsed
        } else {
            Self::Expanded
        }
    }

    pub(crate) fn width(self) -> f32 {
        match self {
            Self::Hidden => 0.,
            Self::Collapsed => COLLAPSED_WIDTH,
            Self::Expanded => TABS_WIDTH,
        }
    }

    /// Whether the toolbar runs over the sidebar, as the top row of the window, rather than
    /// standing beside it. Then the window's buttons sit in the toolbar.
    pub(crate) fn toolbar_on_top(self) -> bool {
        self == Self::Collapsed
    }

    /// Whether going from `self` to `to` slides the sidebar's edge. Only the two modes whose
    /// toolbar sits in the same place can slide: when the toolbar changes shape, a slide would
    /// show the sidebar at widths it never has in either.
    pub(crate) fn slides_to(self, to: Self) -> bool {
        matches!(
            (self, to),
            (Self::Hidden, Self::Expanded) | (Self::Expanded, Self::Hidden)
        )
    }
}

/// How the toolbar is laid out, which depends on where the tabs are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BarLayout {
    /// Under the strip of tabs across the top, which has the window's buttons.
    Strip,
    /// The window's top row, over a sidebar that is collapsed or over a page with its tabs hidden:
    /// the window's buttons, the navigation, the address and the buttons, in one row.
    Row,
    /// Beside the expanded sidebar, which has the window's buttons: the navigation, the address and
    /// the buttons, in a row at the top of the window. The sidebar has the agent's own card, so the
    /// row has no button for it. The bookmarks are in a row under this one, as they are under every
    /// other.
    Side,
}

impl BarLayout {
    pub(crate) fn of(horizontal: bool, mode: RailMode) -> Self {
        if horizontal {
            Self::Strip
        } else if mode == RailMode::Expanded {
            Self::Side
        } else {
            Self::Row
        }
    }

    /// How far under the top of the window the row starts.
    pub(crate) fn top(self) -> f32 {
        match self {
            Self::Strip => tabs::horizontal_height(),
            Self::Row | Self::Side => 0.,
        }
    }

    /// How tall the row is: the canvas's 48 px in every layout.
    pub(crate) fn height(self) -> f32 {
        design_tokens::toolbar::HEIGHT.into()
    }

    /// Whether the address takes the room the buttons leave, a few pixels from each of them, or
    /// stands in the middle of the row with the window's handles to either side. The row that is
    /// the window's top row is its title bar and keeps the handles; under the strip of tabs and
    /// beside the expanded sidebar, which have handles of their own, the address fills the row,
    /// so that no gap beside it grows with the window.
    pub(crate) fn address_fills(self) -> bool {
        self != Self::Row
    }

    /// What the row keeps free after its last button.
    pub(crate) fn inset(self) -> f32 {
        match self {
            Self::Strip => 10.,
            Self::Row | Self::Side => 8.,
        }
    }

    /// Whether the row carries the window's own buttons, where the tabs have none of them to give.
    pub(crate) fn has_window_buttons(self) -> bool {
        self == Self::Row
    }

    /// Whether the badge of a private window stands among the buttons at the row's end, as the
    /// strip, which has the window's buttons at its start, leaves no room for it there.
    pub(crate) fn badge_after(self) -> bool {
        self == Self::Strip
    }

    /// Where the middle of the row's buttons is, from the top of the window.
    pub(crate) fn center(self) -> f32 {
        self.top() + self.height() / 2.
    }
}

#[derive(Default)]
pub(crate) struct RailMotion {
    change: Option<(Instant, f32)>,
}

impl RailMotion {
    /// Moves the sidebar's edge from where it is now to the width of `to`, sliding if the two
    /// modes can.
    pub(crate) fn change(&mut self, from: RailMode, to: RailMode) {
        self.change = from
            .slides_to(to)
            .then(|| (Instant::now(), self.width(from).0));
    }

    /// The sidebar is where it goes, with nothing left to slide.
    pub(crate) fn settle(&mut self) {
        self.change = None;
    }

    /// The sidebar's width and whether it is still moving, when it is in `mode`.
    pub(crate) fn width(&self, mode: RailMode) -> (f32, bool) {
        let target = mode.width();
        let Some((start, from)) = self.change else {
            return (target, false);
        };
        let elapsed = start.elapsed().as_secs_f32() / Duration::from_millis(220).as_secs_f32();
        if elapsed >= 1. {
            return (target, false);
        }
        (from + (target - from) * (1. - (1. - elapsed).powi(4)), true)
    }
}

#[cfg(test)]
mod tests {
    use browser_core::Profile;

    use super::*;

    #[test]
    fn the_profile_decides_the_mode_and_hiding_wins() {
        let mut profile = Profile::default();
        assert_eq!(RailMode::of(&profile, false), RailMode::Expanded);
        profile.collapse_tabs = true;
        assert_eq!(RailMode::of(&profile, false), RailMode::Collapsed);
        profile.hide_tabs = true;
        assert_eq!(RailMode::of(&profile, false), RailMode::Hidden);
        // Tabs across the top, or a window too narrow for a sidebar, leave no sidebar at all.
        profile.hide_tabs = false;
        assert_eq!(RailMode::of(&profile, true), RailMode::Hidden);
    }

    #[test]
    fn only_the_collapsed_sidebar_puts_the_toolbar_on_top() {
        assert!(RailMode::Collapsed.toolbar_on_top());
        assert!(!RailMode::Expanded.toolbar_on_top());
        assert!(!RailMode::Hidden.toolbar_on_top());
    }

    #[test]
    fn the_edge_slides_only_where_the_toolbar_stays_in_place() {
        use RailMode::*;
        assert!(Hidden.slides_to(Expanded) && Expanded.slides_to(Hidden));
        for (from, to) in [
            (Expanded, Collapsed),
            (Collapsed, Expanded),
            (Hidden, Collapsed),
            (Collapsed, Hidden),
        ] {
            assert!(!from.slides_to(to), "{from:?} to {to:?} swaps at once");
        }
        let mut motion = RailMotion::default();
        motion.change(Expanded, Collapsed);
        assert_eq!(motion.width(Collapsed), (COLLAPSED_WIDTH, false));
        motion.change(Hidden, Expanded);
        let (width, moving) = motion.width(Expanded);
        assert!(
            moving && width < TABS_WIDTH,
            "starts at the edge, not at the end"
        );
        // A change that does not slide ends one that is under way.
        motion.change(Expanded, Collapsed);
        assert_eq!(motion.width(Collapsed), (COLLAPSED_WIDTH, false));
    }

    #[test]
    fn the_toolbar_is_laid_out_by_where_the_tabs_are() {
        use RailMode::*;
        assert_eq!(BarLayout::of(true, Hidden), BarLayout::Strip);
        assert_eq!(BarLayout::of(false, Expanded), BarLayout::Side);
        assert_eq!(BarLayout::of(false, Collapsed), BarLayout::Row);
        assert_eq!(BarLayout::of(false, Hidden), BarLayout::Row);
        // Only the row that is the window's top has the window's buttons in it.
        assert!(BarLayout::Row.has_window_buttons());
        assert!(!BarLayout::Side.has_window_buttons() && !BarLayout::Strip.has_window_buttons());
        // Beside the sidebar the row is the window's top row, as it is over a collapsed sidebar:
        // 48 px from the top, so that the middle of its buttons is 24 px down.
        assert_eq!((BarLayout::Side.top(), BarLayout::Side.height()), (0., 48.));
        assert_eq!(BarLayout::Side.center(), 24.);
        assert_eq!(BarLayout::Row.center(), 24.);
        // Under the strip the row is the canvas's: 48 px from the strip's 50, so that its middle,
        // where the buttons are centered, is 74 px from the top of the window.
        assert_eq!(
            (BarLayout::Strip.top(), BarLayout::Strip.height()),
            (50., 48.)
        );
        assert_eq!(BarLayout::Strip.center(), 74.);
    }

    #[test]
    fn the_address_fills_the_row_wherever_the_window_has_handles_elsewhere() {
        // Under the strip and beside the sidebar it follows the buttons by their own gap; only the
        // window's top row, which is its title bar, keeps it in the middle.
        assert!(BarLayout::Strip.address_fills());
        assert!(BarLayout::Side.address_fills());
        assert!(!BarLayout::Row.address_fills());
    }

    #[test]
    fn the_collapsed_tiles_fit_the_collapsed_width() {
        assert_eq!(COLLAPSED_WIDTH - 2. * RAIL_PAD, 36.);
        const { assert!(COLLAPSED_WIDTH < TABS_WIDTH) };
    }
}
