//! What is the same in both themes: corners, motion, the focus ring, the switch, type, and the
//! colours of Sid's mark.

use gpui::Rgba;

use crate::themes::hex;

/// Sid's own blue, the colour of the logo: the agent's mark wherever the agent is shown.
pub const SID_BLUE: Rgba = hex(0x3D6CF5);

/// The colours round a page the agent works in, and of what it uses now (the canvas's gradient of
/// the agent).
pub const AGENT_MARK: [Rgba; 5] = [
    hex(0xF5C451),
    hex(0xF29B7B),
    hex(0x8D9CE8),
    hex(0x5B9BFF),
    hex(0xF5C451),
];

/// Corners.
pub mod radius {
    use gpui::{Pixels, px};

    /// A small button.
    pub const SMALL: Pixels = px(8.);
    /// A row of a list, such as an item in a list of sections.
    pub const ROW: Pixels = px(10.);
    /// A field or a menu.
    pub const FIELD: Pixels = px(12.);
    pub const CARD: Pixels = px(16.);
    /// A sheet over the window.
    pub const SHEET: Pixels = px(18.);
    /// A button, a chip that opens a choice, a choice among a few: the corners of a field, so that
    /// a button and a dropdown side by side match. A rounded rectangle, never a pill.
    pub const BUTTON: Pixels = px(12.);
    /// A pill: a switch, a dot, a count, an avatar. Not a button.
    pub const PILL: Pixels = px(9999.);

    /// The corners of a button of another height: the same shape, a little over a third of it,
    /// from 8 to 12.
    pub fn button(height: f32) -> Pixels {
        px((height * 0.36).round().clamp(8., 12.))
    }
}

/// Motion: quick for hovers, calm for panels, slow for what arrives, all on one curve. A view
/// does not animate when the person has asked for less motion.
pub mod motion {
    use std::time::Duration;

    /// A hover or a press.
    pub const QUICK: Duration = Duration::from_millis(175);
    /// A panel that opens or moves.
    pub const CALM: Duration = Duration::from_millis(260);
    /// What arrives: a section coming in, a sheet rising.
    pub const SLOW: Duration = Duration::from_millis(410);
    /// The canvas's curve, CSS's `cubic-bezier(.24, 1, .4, 1)`: quick to start, long to settle.
    pub const CURVE: [f32; 4] = [0.24, 1., 0.4, 1.];
    /// CSS's own `ease`, which the canvas's colour fades use where they name no curve.
    pub const EASE: [f32; 4] = [0.25, 0.1, 0.25, 1.];

    /// The canvas's curve as an easing: `Animation::new(motion::CALM).with_easing(motion::ease)`.
    pub fn ease(t: f32) -> f32 {
        bezier(CURVE, t)
    }

    /// CSS's `ease` as an easing.
    pub fn css_ease(t: f32) -> f32 {
        bezier(EASE, t)
    }

    /// How far along a CSS `cubic-bezier(x1, y1, x2, y2)` is at `t` of its time.
    pub fn bezier(curve: [f32; 4], t: f32) -> f32 {
        let [x1, y1, x2, y2] = curve;
        let along = |s: f32, a: f32, b: f32| {
            let r = 1. - s;
            3. * r * r * s * a + 3. * r * s * s * b + s * s * s
        };
        // The curve's x rises with s, so halving finds the s whose x is `t`.
        let t = t.clamp(0., 1.);
        let (mut low, mut high) = (0_f32, 1_f32);
        for _ in 0..32 {
            let mid = (low + high) / 2.;
            if along(mid, x1, x2) < t {
                low = mid;
            } else {
                high = mid;
            }
        }
        along((low + high) / 2., y1, y2)
    }
}

/// The focus ring: the theme's ink, this wide, this far out from what has focus.
pub mod focus {
    use gpui::{Pixels, px};

    pub const WIDTH: Pixels = px(2.);
    pub const OFFSET: Pixels = px(2.);
}

/// A switch: a pill track, `switch_off` or `switch_on`, with a round `switch_knob` inset in it.
pub mod switch {
    use std::time::Duration;

    use gpui::{Pixels, px};

    pub const WIDTH: Pixels = px(34.);
    pub const HEIGHT: Pixels = px(20.);
    pub const KNOB: Pixels = px(16.);
    /// From the track's edge to the knob's.
    pub const INSET: Pixels = px(2.);
    /// How far the knob moves when the switch turns on.
    pub const TRAVEL: Pixels = px(14.);
    /// The knob slides on the canvas's curve, while the track's colour fades on CSS's `ease`.
    pub const SLIDE: Duration = Duration::from_millis(220);
    pub const FADE: Duration = Duration::from_millis(200);

    /// The small switch, in a list of extensions.
    pub const SMALL_WIDTH: Pixels = px(26.);
    pub const SMALL_HEIGHT: Pixels = px(16.);
    pub const SMALL_KNOB: Pixels = px(12.);
    pub const SMALL_TRAVEL: Pixels = px(10.);
}

/// Type: Figtree, which comes with Sid, on a scale of sizes with their line heights.
pub mod text {
    use std::{borrow::Cow, sync::Arc};

    use gpui::{App, FontFeatures, FontWeight, Pixels, Styled, px};

    pub const FAMILY: &str = "Figtree";
    /// The system's face, as Sid's other GPUI views name it.
    pub const SYSTEM_FAMILY: &str = ".SystemUIFont";

    /// Figtree's faces, regular, medium, semibold and bold, as they come from its designers
    /// (github.com/erikdkennedy/figtree), under the SIL Open Font License (`fonts/OFL.txt`).
    pub const FONTS: [&[u8]; 4] = [
        include_bytes!("../fonts/Figtree-Regular.ttf"),
        include_bytes!("../fonts/Figtree-Medium.ttf"),
        include_bytes!("../fonts/Figtree-SemiBold.ttf"),
        include_bytes!("../fonts/Figtree-Bold.ttf"),
    ];

    /// Gives the text system Figtree's faces: once, as the app starts, before a view is drawn.
    pub fn install(cx: &mut App) -> gpui::Result<()> {
        let fonts = FONTS.iter().map(|font| Cow::Borrowed(*font)).collect();
        cx.text_system().add_fonts(fonts)
    }

    /// The face to draw in, from the families the text system has
    /// (`cx.text_system().all_font_names()`): Figtree once `install` gave it. GPUI draws a family
    /// it cannot find in Helvetica, not in the system's face, so Figtree is named only when it is
    /// there.
    pub fn family(installed: &[String]) -> &'static str {
        if installed.iter().any(|name| name == FAMILY) {
            FAMILY
        } else {
            SYSTEM_FAMILY
        }
    }

    /// The words of `element` with digits of one width, so that a count in them does not shift as it goes on.
    pub fn steady<E: Styled>(mut element: E) -> E {
        let style = element.text_style().get_or_insert_with(Default::default);
        style.font_features = Some(FontFeatures(Arc::new(vec![("tnum".into(), 1)])));
        element
    }

    /// A size and its line height.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Step {
        pub size: Pixels,
        pub line_height: Pixels,
    }

    const fn step(size: f32, line_height: f32) -> Step {
        Step {
            size: px(size),
            line_height: px(line_height),
        }
    }

    /// A caption, a count, a group's name.
    pub const CAPTION: Step = step(12., 16.);
    /// A row's detail, a chip, a button.
    pub const DETAIL: Step = step(13., 19.);
    pub const BODY: Step = step(14., 20.);
    /// A row's label.
    pub const LABEL: Step = step(15., 21.);
    pub const LEAD: Step = step(16., 22.);
    /// A sheet's title.
    pub const HEADING: Step = step(18., 24.);
    /// A section's title.
    pub const TITLE: Step = step(22., 28.);
    /// A page's title.
    pub const DISPLAY: Step = step(24., 30.);
    pub const HERO: Step = step(28., 34.);
    /// Titles are drawn this much of their size closer, where the text can be tracked.
    pub const TITLE_TRACKING: f32 = -0.015;

    pub const REGULAR: FontWeight = FontWeight::NORMAL;
    pub const SEMIBOLD: FontWeight = FontWeight::SEMIBOLD;
    pub const BOLD: FontWeight = FontWeight::BOLD;

    /// Medium in `family`. The system's face sits a little over 500 on macOS, and GPUI answers a
    /// plain 500 there with Regular.
    pub fn medium(family: &str) -> FontWeight {
        if family == SYSTEM_FAMILY && cfg!(target_os = "macos") {
            FontWeight(520.)
        } else {
            FontWeight::MEDIUM
        }
    }

    #[cfg(test)]
    mod tests {
        use gpui::div;

        use super::*;

        #[test]
        fn a_count_has_digits_of_one_width_whatever_else_is_said_of_its_words() {
            let mut count = steady(div()).text_size(px(12.)).font_weight(SEMIBOLD);
            let style = count.text_style().clone().expect("the words have a style");
            let features = style.font_features.expect("the digits are asked for");
            assert_eq!(features.0.as_slice(), [("tnum".to_owned(), 1)]);
            // Figtree's own digits differ in width, and each of its faces has these besides.
            for font in FONTS {
                assert!(font.windows(4).any(|tag| tag == b"tnum"));
            }
        }
    }
}
