//! What Full Agent draws that is not text: its line icons, Sid's mark (the product's face, with no tile behind it)
//! and the soft blobs of its ground. The host application hands paths under `agent-home/` to `load`.

use std::{
    borrow::Cow,
    sync::{Arc, OnceLock},
};

use gpui::{RenderImage, Rgba, SharedString, Styled, Svg, px, svg};
use image::{Frame, ImageBuffer, Rgba as ImgRgba};

pub const ASSET_PREFIX: &str = "agent-home/";

/// Sid's mark, as the product's icon draws it.
const MARK: &[u8] = include_bytes!("../../../assets/sid-logo.svg");

/// Loads any asset under `"agent-home/..."`.
/// Host applications (such as `crates/desktop`) delegate matching paths here.
pub fn load(path: &str) -> Option<Cow<'static, [u8]>> {
    let rel = path.strip_prefix(ASSET_PREFIX)?;
    if rel == "mark" {
        return Some(Cow::Borrowed(MARK));
    }
    let rest = rel.strip_prefix("icon/")?;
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
    Some(Cow::Owned(markup.into_bytes()))
}

/// Lists embedded paths under `"agent-home/..."`.
pub fn list(path: &str) -> Vec<SharedString> {
    std::iter::once(format!("{ASSET_PREFIX}mark"))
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

/// Sid's mark in one colour.
pub(crate) fn mark(size: f32, color: Rgba) -> Svg {
    svg()
        .path(format!("{ASSET_PREFIX}mark"))
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// The soft blobs the ground is washed with.
pub(crate) struct Blobs {
    pub one: Arc<RenderImage>,
    pub two: Arc<RenderImage>,
    pub three: Arc<RenderImage>,
}

pub(crate) fn blobs() -> &'static Blobs {
    static BLOBS: OnceLock<Blobs> = OnceLock::new();
    BLOBS.get_or_init(|| Blobs {
        one: radial_blob(192, (110, 130, 255), 0.20, 0.72),
        two: radial_blob(192, (120, 210, 255), 0.15, 0.72),
        three: radial_blob(192, (170, 150, 255), 0.13, 0.72),
    })
}

fn radial_blob(size: u32, rgb: (u8, u8, u8), peak_alpha: f32, stop: f32) -> Arc<RenderImage> {
    let mut buf: ImageBuffer<ImgRgba<u8>, Vec<u8>> = ImageBuffer::new(size, size);
    let denom = (size - 1) as f32;
    for y in 0..size {
        let dy = (y as f32 / denom - 0.5) * 2.0;
        for x in 0..size {
            let dx = (x as f32 / denom - 0.5) * 2.0;
            let r = (dx * dx + dy * dy).sqrt();
            let alpha = if r >= 1.0 {
                0
            } else {
                let t = (r / stop).min(1.0);
                // A smooth falloff, like a blurred radial gradient.
                let falloff = (1.0 - t * t).powi(2) * (1.0 - r).clamp(0.0, 1.0).sqrt();
                (peak_alpha * falloff * 255.0).round().clamp(0.0, 255.0) as u8
            };
            // GPUI's `RenderImage` expects BGRA byte order.
            buf.put_pixel(x, y, ImgRgba([rgb.2, rgb.1, rgb.0, alpha]));
        }
    }
    Arc::new(RenderImage::new(vec![Frame::new(buf)]))
}

/// The line icons, on a 24 by 24 grid.
const ICON_PATHS: &[(&str, &str)] = &[
    ("up", r#"<path d="M12 19V5M6 11l6-6 6 6"/>"#),
    ("plus", r#"<path d="M12 5v14M5 12h14"/>"#),
    ("x", r#"<path d="M6 6l12 12M18 6L6 18"/>"#),
    ("check", r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#),
    ("diamond", r#"<path d="M12 4.5l7.5 7.5-7.5 7.5L4.5 12z"/>"#),
    ("chev", r#"<path d="M6 9l6 6 6-6"/>"#),
    ("arrow", r#"<path d="M7 17L17 7M9 7h8v8"/>"#),
    (
        "panel-l",
        r#"<rect x="3.5" y="5" width="17" height="14" rx="3.5"/><path d="M9.5 5v14"/>"#,
    ),
    (
        "panel-r",
        r#"<rect x="3.5" y="5" width="17" height="14" rx="3.5"/><path d="M14.5 5v14"/>"#,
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
        "bell",
        r#"<path d="M6 16v-5a6 6 0 0 1 12 0v5l1.5 2h-15z"/><path d="M10 20.5a2 2 0 0 0 4 0"/>"#,
    ),
    (
        "doc",
        r#"<path d="M6 3h9l4 4v14H6z"/><path d="M14 3v5h5M9 13h7M9 17h5"/>"#,
    ),
    (
        "spark",
        r#"<path d="M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z"/>"#,
    ),
    (
        "sid",
        r#"<path d="M4 12a8 8 0 1 1 3.2 6.4L4 20l1-3.6A8 8 0 0 1 4 12z"/><path d="M12 7.8l1 2.4 2.4 1-2.4 1-1 2.4-1-2.4-2.4-1 2.4-1z" fill="black" stroke="none"/>"#,
    ),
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
    (
        "app",
        r#"<rect x="4" y="4" width="6.5" height="6.5" rx="1.8"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.8"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.8"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.8"/>"#,
    ),
    (
        "tool",
        r#"<path d="M9 3v5M15 3v5M6.5 8h11v3a5.5 5.5 0 0 1-11 0zM12 16.5V21"/>"#,
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_and_the_mark_load_under_the_prefix() {
        for (name, _) in ICON_PATHS {
            let svg = load(&format!("{ASSET_PREFIX}icon/{name}")).expect("an icon");
            assert!(svg.starts_with(b"<svg"), "{name}");
        }
        let thick = load("agent-home/icon/check@2.4").expect("an icon with its own stroke");
        assert!(String::from_utf8_lossy(&thick).contains(r#"stroke-width="2.4""#));
        assert!(load("agent-home/mark").is_some_and(|mark| mark.starts_with(b"<svg")));
        assert!(load("agent-home/icon/none").is_none() && load("other/mark").is_none());
        assert_eq!(list("agent-home/").len(), ICON_PATHS.len() + 1);
    }
}
