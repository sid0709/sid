//! The light the start page stands in, drawn as pictures from SVG, since GPUI has no radial
//! gradient of its own: the ground, a warm glow at its top right and the light of the colorway at
//! its top left, which stretch with the page as the canvas's percentages do (`ground`); and the
//! rainbow arc over the page's top, the bottom of a ring of light 2000 pt across that stands
//! 1865 pt above the page (`arc`). The app's assets serve the pictures (`asset`).

use design_tokens::pane;
use gpui::{ImageSource, Img, ObjectFit, Resource, img, prelude::*, px, relative};

/// The ground's picture: as wide and tall as the page once stretched; its own size is the size it
/// is drawn at before, which the glows' softness hides.
const GROUND: (u32, u32) = (600, 400);
/// The part of the ring the page shows: 1000 pt across its middle and its bottom 135 pt.
const ARC_WIDTH: f32 = 1000.;
const ARC_HEIGHT: f32 = 135.;
/// A page narrower than the ring has a picture of its own, made for a width in these steps and
/// stretched the rest, so that a window being resized does not ask for one at every point.
const ARC_STEP: f32 = 40.;

/// The page's ground in the theme, with the light of the colorway `light` (none for none). It is as
/// round as the page's card: GPUI clips what is in a card to a rectangle, so a picture that reaches
/// the card's corners has to be round itself.
pub(super) fn ground(dark: bool, light: Option<u32>) -> Img {
    img(ImageSource::Resource(Resource::Embedded(
        ground_path(dark, light).into(),
    )))
    .absolute()
    .inset_0()
    .size_full()
    .rounded(pane::RADIUS)
    .object_fit(ObjectFit::Fill)
}

/// The rainbow arc at the top of a page `width` wide, in the middle of it, and how strong it is:
/// fainter in the dark, stronger where a colorway lights the page. On a page narrower than the ring,
/// whose corners it reaches, the picture is as wide as the page and as round.
pub(super) fn arc(width: f32, dark: bool, light: Option<u32>) -> (Img, f32) {
    let strength = match (dark, light) {
        (true, _) => 0.3,
        (false, Some(_)) => 0.5,
        (false, None) => 0.36,
    };
    let arc = img(ImageSource::Resource(Resource::Embedded(
        format!("start/arc-{}.svg", arc_shown(width)).into(),
    )))
    .absolute()
    .top_0()
    .h(px(ARC_HEIGHT));
    let arc = if width >= ARC_WIDTH {
        arc.left(relative(0.5))
            .ml(px(-ARC_WIDTH / 2.))
            .w(px(ARC_WIDTH))
    } else {
        arc.left_0()
            .w_full()
            .rounded_t(pane::RADIUS)
            .object_fit(ObjectFit::Fill)
    };
    (arc, strength)
}

/// `arc`, on a page `width` wide, with its foot `by` above its place, as it is on its way down. The
/// picture that has round corners keeps them at the page's, and is that much less tall instead.
pub(super) fn raised(arc: Img, width: f32, by: f32) -> Img {
    if width >= ARC_WIDTH {
        arc.top(px(-by))
    } else {
        arc.h(px(ARC_HEIGHT - by))
    }
}

/// How much of the ring's width the picture for a page `width` wide shows.
fn arc_shown(width: f32) -> u32 {
    let steps = (width / ARC_STEP).round();
    (steps * ARC_STEP).clamp(ARC_STEP, ARC_WIDTH) as u32
}

fn ground_path(dark: bool, light: Option<u32>) -> String {
    format!(
        "start/ground-{}-{}.svg",
        if dark { "dark" } else { "light" },
        light.map_or_else(|| "none".to_owned(), |color| format!("{color:06x}"))
    )
}

/// The SVG of a picture of the start page, by the path `ground` and `arc` give it.
pub(crate) fn asset(path: &str) -> Option<String> {
    let name = path.strip_prefix("start/")?.strip_suffix(".svg")?;
    if let Some(width) = name.strip_prefix("arc-") {
        return width
            .parse()
            .ok()
            .filter(|width| (1..=ARC_WIDTH as u32).contains(width))
            .map(arc_svg);
    }
    let (theme, light) = name.strip_prefix("ground-")?.split_once('-')?;
    let dark = match theme {
        "dark" => true,
        "light" => false,
        _ => return None,
    };
    let light = match light {
        "none" => None,
        hex => Some(
            u32::from_str_radix(hex, 16)
                .ok()
                .filter(|c| *c <= 0xFF_FF_FF)?,
        ),
    };
    Some(ground_svg(dark, light))
}

/// A glow as the canvas's `radial-gradient(rx% ry% at cx% cy%, colour 0%, transparent 70%)`, in a
/// picture whose view is 100 by 100 and is stretched to the page: an ellipse `rx` of its width
/// across and `ry` of its height tall.
fn glow(id: &str, color: u32, alpha: f32, (cx, cy): (f32, f32), (rx, ry): (f32, f32)) -> String {
    let scale = ry / rx;
    format!(
        r##"<radialGradient id="{id}" gradientUnits="userSpaceOnUse" cx="{cx}" cy="{cy}" r="{rx}" gradientTransform="translate({cx} {cy}) scale(1 {scale}) translate({nx} {ny})"><stop offset="0" stop-color="#{color:06x}" stop-opacity="{alpha}"/><stop offset=".7" stop-color="#{color:06x}" stop-opacity="0"/></radialGradient>"##,
        nx = -cx,
        ny = -cy,
    )
}

/// The ground: the warm paper (or the dark's brown-black) from top to bottom, a warm glow at the top
/// right, and over it the colorway's light at the top left.
fn ground_svg(dark: bool, light: Option<u32>) -> String {
    let stops = if dark {
        r##"<stop offset="0" stop-color="#121110"/><stop offset="1" stop-color="#171512"/>"##
    } else {
        r##"<stop offset="0" stop-color="#F5F0E8"/><stop offset=".55" stop-color="#FAF7F2"/><stop offset="1" stop-color="#FBF9F5"/>"##
    };
    let warm = if dark {
        glow("warm", 0x7688FF, 0.1, (86., 0.), (46., 52.))
    } else {
        let alpha = if light.is_some() { 0.42 } else { 0.32 };
        glow("warm", 0xFFCC9E, alpha, (86., 0.), (46., 52.))
    };
    let tint = light.map(|color| {
        let alpha = if dark { 0.2 } else { 0.3 };
        glow("tint", color, alpha, (22., -6.), (60., 62.))
    });
    let (width, height) = GROUND;
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 100 100" preserveAspectRatio="none"><defs><linearGradient id="paper" x1="0" y1="0" x2="0" y2="1">{stops}</linearGradient>{warm}{tint_def}</defs><rect width="100" height="100" fill="url(#paper)"/><rect width="100" height="100" fill="url(#warm)"/>{tint_rect}</svg>"##,
        tint_def = tint.as_deref().unwrap_or(""),
        tint_rect = if tint.is_some() {
            r##"<rect width="100" height="100" fill="url(#tint)"/>"##
        } else {
            ""
        },
    )
}

/// The ring of light, as the canvas's `radial-gradient(closest-side, …)` on a disc 2000 across: clear
/// to 90% of its radius, then red, orange, yellow, green, blue and violet, and clear again by
/// 99.5%. The picture is the bottom middle of the disc that the page shows, `width` across.
fn arc_svg(width: u32) -> String {
    const STOPS: [(f32, &str, f32); 8] = [
        (0.9, "FFFFFF", 0.),
        (0.925, "FF8080", 0.55),
        (0.936, "FFBA60", 0.55),
        (0.947, "FAE270", 0.5),
        (0.958, "7AD6A0", 0.5),
        (0.969, "6EA4FF", 0.55),
        (0.98, "A880FF", 0.5),
        (0.995, "FFFFFF", 0.),
    ];
    let stops: String = STOPS
        .iter()
        .map(|(offset, color, alpha)| {
            format!(r##"<stop offset="{offset}" stop-color="#{color}" stop-opacity="{alpha}"/>"##)
        })
        .collect();
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="{x} 1865 {w} {h}"><defs><radialGradient id="ring" gradientUnits="userSpaceOnUse" cx="1000" cy="1000" r="1000">{stops}</radialGradient></defs><circle cx="1000" cy="1000" r="1000" fill="url(#ring)"/></svg>"##,
        x = 1000. - width as f32 / 2.,
        w = width,
        h = ARC_HEIGHT,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ground_the_page_asks_for_is_served() {
        for dark in [false, true] {
            for light in [None, Some(0xFBAF58), Some(0x5685FB)] {
                let svg = asset(&ground_path(dark, light)).expect("served");
                assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
                assert_eq!(svg.contains("url(#tint)"), light.is_some());
            }
        }
        assert!(
            asset("start/arc-1000.svg")
                .is_some_and(|svg| svg.contains(r#"viewBox="500 1865 1000 135""#))
        );
        assert!(asset("start/arc-0.svg").is_none() && asset("start/arc-1040.svg").is_none());
        assert!(asset("start/ground-dim-none.svg").is_none());
        assert!(asset("start/ground-light-zz.svg").is_none());
        assert!(asset("other.svg").is_none());
    }

    #[test]
    fn the_arc_is_fainter_in_the_dark_and_stronger_in_a_colorway() {
        assert_eq!(arc(1000., true, Some(1)).1, 0.3);
        assert_eq!(arc(1000., false, Some(1)).1, 0.5);
        assert_eq!(arc(1000., false, None).1, 0.36);
    }

    /// What reaches the page's corners is round there, and the ring stays so on its way down: its
    /// picture is not lifted off the page's top, as the one that is clear of the corners is.
    #[test]
    fn the_pictures_are_as_round_as_the_pages_card() {
        let round = Some(pane::RADIUS.into());
        let mut ground = ground(false, None);
        let corners = &ground.style().corner_radii;
        assert_eq!((corners.top_left, corners.bottom_right), (round, round));
        let ring = |width| {
            let mut ring = raised(arc(width, false, None).0, width, 48.);
            let style = ring.style();
            let corners = (style.corner_radii.top_left, style.corner_radii.top_right);
            (style.inset.top, style.size.height, corners)
        };
        let at = |top: f32, height: f32| (Some(px(top).into()), Some(px(height).into()));
        let ((top, height), (lifted, whole)) = (at(0., 87.), at(-48., 135.));
        assert_eq!(ring(856.), (top, height, (round, round)));
        assert_eq!(ring(1200.), (lifted, whole, (None, None)));
    }

    /// The ring is a picture of its middle, as wide as the page, wherever it reaches the corners.
    #[test]
    fn a_narrow_page_has_the_ring_as_wide_as_itself() {
        assert_eq!(
            [1440., 1000., 979., 856., 10.].map(arc_shown),
            [1000, 1000, 960, 840, 40]
        );
        for width in (10..1500).step_by(7) {
            assert!(asset(&format!("start/arc-{}.svg", arc_shown(width as f32))).is_some());
        }
        // On a wider page, which leaves 8 pt at each side, the ring's outside is above the page's
        // top before it comes to the corners, so its picture needs no round ones.
        let half = ARC_WIDTH / 2. - 8.;
        assert!((995_f32.powi(2) - half.powi(2)).sqrt() < 865.);
    }
}
