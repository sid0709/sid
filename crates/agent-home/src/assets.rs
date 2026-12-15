use std::{
    borrow::Cow,
    io::Cursor,
    sync::{Arc, OnceLock},
};

use gpui::{
    ImageSource, Img, RenderImage, Resource, Rgba, SharedString, Styled, Svg, img, px, svg,
};
use image::{AnimationDecoder, Frame, ImageBuffer, Rgba as ImgRgba, codecs::webp::WebPDecoder};

use crate::model::SidClip;

pub const ASSET_PREFIX: &str = "agent-home/";

/// Loads any asset under `"agent-home/..."`.
/// Host applications (such as `crates/desktop`) delegate matching paths here.
pub fn load(path: &str) -> Option<Cow<'static, [u8]>> {
    let rel = path.strip_prefix(ASSET_PREFIX)?;
    if let Some(name) = rel.strip_prefix("img/") {
        return IMAGES
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, bytes)| Cow::Borrowed(*bytes));
    }
    if let Some(rest) = rel.strip_prefix("icon/") {
        let (name, stroke) = match rest.split_once('@') {
            Some((n, w)) => (n, w),
            None => (rest, "1.8"),
        };
        let artwork = ICON_PATHS
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, d)| *d)?;
        let markup = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{artwork}</svg>"#
        );
        return Some(Cow::Owned(markup.into_bytes()));
    }
    None
}

/// Lists embedded paths under `"agent-home/..."`.
pub fn list(path: &str) -> Vec<SharedString> {
    IMAGES
        .iter()
        .map(|(k, _)| format!("{ASSET_PREFIX}img/{k}"))
        .chain(
            ICON_PATHS
                .iter()
                .map(|(k, _)| format!("{ASSET_PREFIX}icon/{k}")),
        )
        .filter(|full| full.starts_with(path))
        .map(SharedString::from)
        .collect()
}

pub(crate) fn sf_icon(name: &'static str, size: f32, color: Rgba) -> Svg {
    svg()
        .path(format!("{ASSET_PREFIX}icon/{name}"))
        .size(px(size))
        .flex_none()
        .text_color(color)
}

pub(crate) fn sf_icon_w(name: &'static str, size: f32, stroke: &'static str, color: Rgba) -> Svg {
    svg()
        .path(format!("{ASSET_PREFIX}icon/{name}@{stroke}"))
        .size(px(size))
        .flex_none()
        .text_color(color)
}

pub(crate) fn card_img(key: &'static str) -> Img {
    img(ImageSource::Resource(Resource::Embedded(
        format!("{ASSET_PREFIX}img/{key}").into(),
    )))
}

const IMAGES: &[(&str, &[u8])] = &[
    ("av", include_bytes!("../assets/images/av.jpg")),
    ("vase", include_bytes!("../assets/images/vase.jpg")),
    ("teaset", include_bytes!("../assets/images/teaset.jpg")),
    ("class", include_bytes!("../assets/images/class.jpg")),
    ("mori", include_bytes!("../assets/images/mori.jpg")),
    ("ondo", include_bytes!("../assets/images/ondo.jpg")),
    ("saffron", include_bytes!("../assets/images/saffron.jpg")),
];

pub(crate) fn clip_bytes(clip: SidClip) -> &'static [u8] {
    match clip {
        SidClip::Intro => include_bytes!("../assets/clips/intro.webp"),
        SidClip::Idle => include_bytes!("../assets/clips/idle.webp"),
        SidClip::Listen => include_bytes!("../assets/clips/listen.webp"),
        SidClip::Think => include_bytes!("../assets/clips/think.webp"),
        SidClip::Work => include_bytes!("../assets/clips/work.webp"),
        SidClip::Present => include_bytes!("../assets/clips/present.webp"),
        SidClip::Done => include_bytes!("../assets/clips/done.webp"),
        SidClip::Humor => include_bytes!("../assets/clips/humor.webp"),
    }
}

/// Decodes the bundled clips into multi-frame BGRA images.
/// Partial WebP frames must blend onto a cleared canvas. The pinned decoder
/// ignores the horizontal offset of partial frames that replace the canvas.
pub(crate) fn decode_clip(clip: SidClip) -> Option<Arc<RenderImage>> {
    let bytes = clip_bytes(clip);
    let mut decoder = WebPDecoder::new(Cursor::new(bytes)).ok()?;
    let _ = decoder.set_background_color(ImgRgba([0, 0, 0, 0]));
    let mut frames = Vec::new();
    // image 0.25.1's WebP iterator reports end-of-animation as an error.
    for mut frame in decoder.into_frames().map_while(Result::ok) {
        for px in frame.buffer_mut().chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        frames.push(frame);
    }
    if frames.is_empty() {
        return None;
    }
    Some(Arc::new(RenderImage::new(frames)))
}

/// Decodes just frame 0 of a clip quickly for immediate first-frame display.
pub(crate) fn decode_clip_first_frame(clip: SidClip) -> Option<Arc<RenderImage>> {
    let bytes = clip_bytes(clip);
    let mut decoder = WebPDecoder::new(Cursor::new(bytes)).ok()?;
    let _ = decoder.set_background_color(ImgRgba([0, 0, 0, 0]));
    let mut frame = decoder.into_frames().next()?.ok()?;
    for px in frame.buffer_mut().chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![frame])))
}

/// Procedural soft GPU textures (smooth radial glows, glossy sphere discs, aurora blobs).
pub(crate) struct ProceduralTextures {
    pub aurora_1: Arc<RenderImage>,
    pub aurora_2: Arc<RenderImage>,
    pub aurora_3: Arc<RenderImage>,
    pub portal_glow_light: Arc<RenderImage>,
    pub portal_glow_dark: Arc<RenderImage>,
    pub portal_disc_light: Arc<RenderImage>,
    pub portal_disc_dark: Arc<RenderImage>,
    pub pulse_head_light: Arc<RenderImage>,
    pub pulse_head_dark: Arc<RenderImage>,
    pub flow_dot_light: Arc<RenderImage>,
    pub flow_dot_dark: Arc<RenderImage>,
}

pub(crate) fn textures() -> &'static ProceduralTextures {
    static TEX: OnceLock<ProceduralTextures> = OnceLock::new();
    TEX.get_or_init(|| ProceduralTextures {
        aurora_1: radial_blob(192, (110, 130, 255), 0.24, 0.72),
        aurora_2: radial_blob(192, (120, 210, 255), 0.20, 0.72),
        aurora_3: radial_blob(192, (170, 150, 255), 0.16, 0.72),
        portal_glow_light: radial_blob(192, (74, 99, 255), 0.26, 0.65),
        portal_glow_dark: radial_blob(192, (124, 139, 255), 0.34, 0.65),
        portal_disc_light: portal_disc(256, false),
        portal_disc_dark: portal_disc(256, true),
        pulse_head_light: pulse_head(64, (74, 99, 255)),
        pulse_head_dark: pulse_head(64, (124, 139, 255)),
        flow_dot_light: radial_blob(32, (74, 99, 255), 0.85, 0.95),
        flow_dot_dark: radial_blob(32, (124, 139, 255), 0.90, 0.95),
    })
}

fn bgra_image(size: u32, mut pixel_fn: impl FnMut(f32, f32) -> [u8; 4]) -> Arc<RenderImage> {
    let mut buf: ImageBuffer<ImgRgba<u8>, Vec<u8>> = ImageBuffer::new(size, size);
    let denom = (size - 1) as f32;
    for y in 0..size {
        let ny = y as f32 / denom;
        for x in 0..size {
            let nx = x as f32 / denom;
            let [r, g, b, a] = pixel_fn(nx, ny);
            // GPUI RenderImage expects BGRA byte order.
            buf.put_pixel(x, y, ImgRgba([b, g, r, a]));
        }
    }
    Arc::new(RenderImage::new(vec![Frame::new(buf)]))
}

fn radial_blob(size: u32, rgb: (u8, u8, u8), peak_alpha: f32, stop: f32) -> Arc<RenderImage> {
    bgra_image(size, |nx, ny| {
        let dx = (nx - 0.5) * 2.0;
        let dy = (ny - 0.5) * 2.0;
        let r = (dx * dx + dy * dy).sqrt();
        if r >= 1.0 {
            return [rgb.0, rgb.1, rgb.2, 0];
        }
        let t = (r / stop).min(1.0);
        // Smooth cubic falloff matching CSS radial-gradient + blur(60px)
        let falloff = (1.0 - t * t).powi(2) * (1.0 - r).clamp(0.0, 1.0).sqrt();
        let a = (peak_alpha * falloff * 255.0).round().clamp(0.0, 255.0) as u8;
        [rgb.0, rgb.1, rgb.2, a]
    })
}

fn portal_disc(size: u32, dark: bool) -> Arc<RenderImage> {
    bgra_image(size, |nx, ny| {
        let cx = (nx - 0.5) * 2.0;
        let cy = (ny - 0.5) * 2.0;
        let edge_r = (cx * cx + cy * cy).sqrt();
        if edge_r > 1.0 {
            return [0, 0, 0, 0];
        }
        let edge_aa = ((1.0 - edge_r) * (size as f32 * 0.35)).clamp(0.0, 1.0);
        // Specular center at (50%, 35%) matching CSS radial-gradient(circle at 50% 35%, ...)
        let dx = nx - 0.5;
        let dy = ny - 0.35;
        let d = ((dx * dx + dy * dy).sqrt() / 0.72).clamp(0.0, 1.0);
        if dark {
            let r = lerp(68.0, 20.0, d);
            let g = lerp(78.0, 24.0, d);
            let b = lerp(124.0, 42.0, d);
            let inner_rim = ((edge_r - 0.72).max(0.0) / 0.28).powi(2) * 0.14;
            let a = (lerp(0.60, 0.68, d) + inner_rim) * edge_aa;
            [
                (r + inner_rim * 124.0).min(255.0) as u8,
                (g + inner_rim * 139.0).min(255.0) as u8,
                (b + inner_rim * 255.0).min(255.0) as u8,
                (a * 255.0).round().clamp(0.0, 255.0) as u8,
            ]
        } else {
            // White highlight fading softly with subtle bottom indigo inner tint
            let bottom_tint = ((ny - 0.65).max(0.0) / 0.35).powi(2) * 0.12;
            let r = lerp(255.0, 232.0, bottom_tint);
            let g = lerp(255.0, 238.0, bottom_tint);
            let b = 255.0;
            let a = lerp(0.95, 0.44, d.powf(0.85)) * edge_aa;
            [
                r as u8,
                g as u8,
                b as u8,
                (a * 255.0).round().clamp(0.0, 255.0) as u8,
            ]
        }
    })
}

fn pulse_head(size: u32, acc: (u8, u8, u8)) -> Arc<RenderImage> {
    bgra_image(size, |nx, ny| {
        let dx = (nx - 0.5) * 2.0;
        let dy = (ny - 0.5) * 2.0;
        let r = (dx * dx + dy * dy).sqrt().clamp(0.0, 1.0);
        let (rf, gf, bf, af) = if r < 0.25 {
            let t = r / 0.25;
            (
                lerp(255.0, acc.0 as f32, t),
                lerp(255.0, acc.1 as f32, t),
                lerp(255.0, acc.2 as f32, t),
                lerp(0.96, 0.80, t),
            )
        } else {
            let t = (r - 0.25) / 0.75;
            (
                acc.0 as f32,
                acc.1 as f32,
                acc.2 as f32,
                0.80 * (1.0 - t).powi(2),
            )
        };
        [
            rf.round().clamp(0.0, 255.0) as u8,
            gf.round().clamp(0.0, 255.0) as u8,
            bf.round().clamp(0.0, 255.0) as u8,
            (af * 255.0).round().clamp(0.0, 255.0) as u8,
        ]
    })
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Exact SVG icon set from `assets/sid-concepts-v4/sid-home-sf.html` (+ `browser`).
const ICON_PATHS: &[(&str, &str)] = &[
    (
        "search",
        r#"<circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/>"#,
    ),
    (
        "mic",
        r#"<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21"/>"#,
    ),
    (
        "sid",
        r#"<path d="M4 12a8 8 0 1 1 3.2 6.4L4 20l1-3.6A8 8 0 0 1 4 12z"/><path d="M12 7.8l1 2.4 2.4 1-2.4 1-1 2.4-1-2.4-2.4-1 2.4-1z" fill="black" stroke="none"/>"#,
    ),
    (
        "smile",
        r#"<circle cx="12" cy="12" r="9"/><path d="M8.5 14.5a4 4 0 0 0 7 0M9 9.5h.01M15 9.5h.01"/>"#,
    ),
    (
        "sound",
        r#"<path d="M4 9v6h4l5 4V5L8 9z"/><path d="M16.5 8.5a5 5 0 0 1 0 7M19 6a8.5 8.5 0 0 1 0 12"/>"#,
    ),
    (
        "calm",
        r#"<path d="M3 10c3-3 6-3 9 0s6 3 9 0M3 15c3-3 6-3 9 0s6 3 9 0"/>"#,
    ),
    (
        "moon",
        r#"<path d="M20 14.5A8 8 0 1 1 9.5 4a6.5 6.5 0 0 0 10.5 10.5z"/>"#,
    ),
    (
        "cal",
        r#"<rect x="3.5" y="5" width="17" height="15" rx="3"/><path d="M3.5 10h17M8 3v4M16 3v4"/>"#,
    ),
    (
        "mail",
        r#"<rect x="3" y="5.5" width="18" height="13" rx="3"/><path d="M4 7.5l8 5.5 8-5.5"/>"#,
    ),
    (
        "bell",
        r#"<path d="M6 16v-5a6 6 0 0 1 12 0v5l1.5 2h-15z"/><path d="M10 20.5a2 2 0 0 0 4 0"/>"#,
    ),
    (
        "box",
        r#"<path d="M3.5 7.5L12 3l8.5 4.5v9L12 21l-8.5-4.5z"/><path d="M3.5 7.5L12 12l8.5-4.5M12 12v9"/>"#,
    ),
    (
        "plane",
        r#"<path d="M2.5 13.5l7-1.5 4-7.5c.6-1.1 2.2-1.1 2.4.1.1.4 0 .8-.2 1.2L13 12l6.5-1.4c1.1-.2 2 .9 1.5 1.9l-.3.4-16.4 4.1z"/><path d="M3 20.5h18"/>"#,
    ),
    (
        "bag",
        r#"<path d="M5 8h14l-1 12H6z"/><path d="M9 8V6.5a3 3 0 0 1 6 0V8"/>"#,
    ),
    (
        "card",
        r#"<rect x="3" y="5.5" width="18" height="13" rx="3"/><path d="M3 10h18M7 15h3"/>"#,
    ),
    (
        "pin",
        r#"<path d="M12 21s-6.5-5.6-6.5-11a6.5 6.5 0 0 1 13 0C18.5 15.4 12 21 12 21z"/><circle cx="12" cy="10" r="2.3"/>"#,
    ),
    (
        "tag",
        r#"<path d="M3.5 12.5V4h8.5l8.5 8.5-8.5 8.5z"/><circle cx="8" cy="8.5" r="1.4"/>"#,
    ),
    (
        "fork",
        r#"<path d="M7 3v8M5 3v5a2 2 0 0 0 4 0V3M7 11v10M17 21V3c-2.2 1.5-3.5 4-3.5 7.5H17"/>"#,
    ),
    ("check", r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#),
    ("chev", r#"<path d="M6 9l6 6 6-6"/>"#),
    (
        "play",
        r#"<path d="M8 5.5v13l10.5-6.5z" fill="black" stroke="none"/>"#,
    ),
    (
        "phone",
        r#"<path d="M5 4h4l2 5-2.5 1.5a11 11 0 0 0 5 5L15 13l5 2v4a2 2 0 0 1-2 2A16 16 0 0 1 3 6a2 2 0 0 1 2-2z"/>"#,
    ),
    (
        "doc",
        r#"<path d="M6 3h9l4 4v14H6z"/><path d="M14 3v5h5M9 13h7M9 17h5"/>"#,
    ),
    (
        "car",
        r#"<path d="M4 16v-4l2-5h12l2 5v4zM4 16v2.5h3V16M17 16v2.5h3V16M4 12h16"/>"#,
    ),
    (
        "spark",
        r#"<path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z"/>"#,
    ),
    ("arrow", r#"<path d="M7 17L17 7M9 7h8v8"/>"#),
    (
        "browser",
        r#"<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18"/>"#,
    ),
    (
        "repeat",
        r#"<path d="M17 2l3 3-3 3"/><path d="M4 11V9a4 4 0 0 1 4-4h12M7 22l-3-3 3-3"/><path d="M20 13v2a4 4 0 0 1-4 4H4"/>"#,
    ),
    (
        "clock",
        r#"<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>"#,
    ),
    (
        "hand",
        r#"<path d="M8 13V5.5a1.5 1.5 0 0 1 3 0V12M11 11V4a1.5 1.5 0 0 1 3 0v7M14 11V5.5a1.5 1.5 0 0 1 3 0V14"/><path d="M8 13l-1.6-1.6a1.6 1.6 0 0 0-2.3 2.3L8 18c1.2 1.5 2.6 3 5.5 3h.5a6 6 0 0 0 6-6V9.5a1.5 1.5 0 0 0-3 0"/>"#,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_avatar_animations_decode_all_frames() {
        for clip in SidClip::all() {
            let image = decode_clip(clip).expect("the bundled avatar clip decodes");
            assert!(image.frame_count() >= 60);
            for index in 0..image.frame_count() {
                let bytes = image.as_bytes(index).unwrap();
                assert_eq!(bytes.len(), 256 * 256 * 4);
                let mut visible = 0;
                for (pixel, bgra) in bytes.chunks_exact(4).enumerate() {
                    if bgra[3] != 0 {
                        assert!(
                            (24..240).contains(&(pixel % 256)),
                            "{clip:?} frame {index} spills outside the centered silhouette"
                        );
                        visible += 1;
                    }
                }
                assert!(visible > 0, "{clip:?} frame {index} is empty");
            }
        }
    }
}
