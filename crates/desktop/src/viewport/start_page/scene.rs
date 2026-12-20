//! The light the start page stands in, drawn as pictures from SVG, since GPUI has no radial
//! gradient of its own: the ground, a warm glow at its top right and the light of the colorway at
//! its top left, which stretch with the page as the canvas's percentages do (`ground`); and the
//! rainbow arc over the page's top, the bottom of a ring of light 2000 pt across that stands
//! 1865 pt above the page (`arc`). The app's assets serve the pictures (`asset`).

use gpui::{ImageSource, Img, ObjectFit, Resource, img, prelude::*, px, relative};

/// The ground's picture: as wide and tall as the page once stretched; its own size is the size it
/// is drawn at before, which the glows' softness hides.
const GROUND: (u32, u32) = (600, 400);
/// The part of the ring the page shows: 1000 pt across its middle and its bottom 135 pt.
const ARC_WIDTH: f32 = 1000.;
const ARC_HEIGHT: f32 = 135.;

/// The page's ground in the theme, with the light of the colorway `light` (none for none).
pub(super) fn ground(dark: bool, light: Option<u32>) -> Img {
    img(ImageSource::Resource(Resource::Embedded(
        ground_path(dark, light).into(),
    )))
    .absolute()
    .inset_0()
    .size_full()
    .object_fit(ObjectFit::Fill)
}

/// The rainbow arc at the page's top, in the middle of its width, and how strong it is: fainter
/// in the dark, stronger where a colorway lights the page.
pub(super) fn arc(dark: bool, light: Option<u32>) -> (Img, f32) {
    let strength = match (dark, light) {
        (true, _) => 0.3,
        (false, Some(_)) => 0.5,
        (false, None) => 0.36,
    };
    let arc = img(ImageSource::Resource(Resource::Embedded(
        "start/arc.svg".into(),
    )))
    .absolute()
    .top_0()
    .left(relative(0.5))
    .ml(px(-ARC_WIDTH / 2.))
    .w(px(ARC_WIDTH))
    .h(px(ARC_HEIGHT));
    (arc, strength)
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
    if name == "arc" {
        return Some(arc_svg());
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
/// 99.5%. The picture is the bottom middle of the disc that the page shows.
fn arc_svg() -> String {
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
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="500 1865 {w} {h}"><defs><radialGradient id="ring" gradientUnits="userSpaceOnUse" cx="1000" cy="1000" r="1000">{stops}</radialGradient></defs><circle cx="1000" cy="1000" r="1000" fill="url(#ring)"/></svg>"##,
        w = ARC_WIDTH,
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
        assert!(asset("start/arc.svg").is_some_and(|svg| svg.contains("FF8080")));
        assert!(asset("start/ground-dim-none.svg").is_none());
        assert!(asset("start/ground-light-zz.svg").is_none());
        assert!(asset("other.svg").is_none());
    }

    #[test]
    fn the_arc_is_fainter_in_the_dark_and_stronger_in_a_colorway() {
        assert_eq!(arc(true, Some(1)).1, 0.3);
        assert_eq!(arc(false, Some(1)).1, 0.5);
        assert_eq!(arc(false, None).1, 0.36);
    }
}
