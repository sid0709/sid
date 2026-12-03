use gpui::{
    AnyElement, FontWeight, ImageSource, Img, Resource, Styled, div, img, prelude::*, px, rgb,
};
use url::Url;

use super::icon;

pub(super) const ASSETS: &[(&str, &[u8])] = &[
    (
        "sid-glow.svg",
        include_bytes!("../../assets/chrome/sid-glow.svg"),
    ),
    (
        "favorite-outline.svg",
        include_bytes!("../../assets/chrome/favorite-outline.svg"),
    ),
    (
        "github-light.svg",
        include_bytes!("../../assets/chrome/github-light.svg"),
    ),
    (
        "github.svg",
        include_bytes!("../../assets/chrome/github.svg"),
    ),
    (
        "linear.svg",
        include_bytes!("../../assets/chrome/linear.svg"),
    ),
    (
        "youtube.svg",
        include_bytes!("../../assets/chrome/youtube.svg"),
    ),
    ("figma.svg", include_bytes!("../../assets/chrome/figma.svg")),
    (
        "vignette.svg",
        include_bytes!("../../assets/chrome/vignette.svg"),
    ),
];

pub(super) const SHAPES: &[(&str, (f32, &str))] = &[
    (
        "rail",
        (
            1.8,
            r#"<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><path d="M9 4.5v15"/>"#,
        ),
    ),
    (
        "globe",
        (
            1.7,
            r#"<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18"/>"#,
        ),
    ),
    (
        "bookmark",
        (
            1.8,
            r#"<path d="M6 20V5a1 1 0 0 1 1-1h10a1 1 0 0 1 1 1v15l-6-4z"/>"#,
        ),
    ),
    (
        "folder",
        (
            1.8,
            r#"<path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>"#,
        ),
    ),
    (
        "star-fill",
        (
            0.,
            r#"<path fill="black" d="M12 3.6l2.55 5.2 5.75.84-4.16 4.05.98 5.72L12 16.72 6.88 19.4l.98-5.72L3.7 9.64l5.75-.84z"/>"#,
        ),
    ),
    (
        "pin",
        (
            1.8,
            r#"<path d="m14.5 3 6.5 6.5-3 1.5-2.6 5.2-2.1 1.3-6.8-6.8 1.3-2.1L13 6zM10 14l-6 6"/>"#,
        ),
    ),
    (
        "code",
        (2., r#"<path d="M8 7l-5 5 5 5m8-10 5 5-5 5M14 4l-4 16"/>"#),
    ),
    (
        "research",
        (
            1.8,
            r#"<path d="M9 3h6m-5 0v6l-5.6 8.6A2 2 0 0 0 6.1 21h11.8a2 2 0 0 0 1.7-3.4L14 9V3M7 15h10"/>"#,
        ),
    ),
    (
        "person",
        (
            1.8,
            r#"<circle cx="12" cy="8" r="3"/><path d="M5 20v-1a7 7 0 0 1 14 0v1"/>"#,
        ),
    ),
    (
        "moon",
        (
            1.5,
            r#"<circle cx="12" cy="12" r="9.2"/><circle fill="black" cx="12" cy="12" r="7.1"/>"#,
        ),
    ),
    (
        "plane",
        (
            1.8,
            r#"<path d="M21 3l-7 18-3.6-7.4L3 10zM10.4 13.6 21 3"/>"#,
        ),
    ),
    ("move", (1.8, r#"<path d="M4 12h16m-5-5 5 5-5 5"/>"#)),
    (
        "split",
        (
            1.8,
            r#"<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M12 5v14"/>"#,
        ),
    ),
];

pub(crate) fn embedded(asset: &'static str) -> Img {
    img(ImageSource::Resource(Resource::Embedded(asset.into())))
}

pub(crate) fn site_icon(address: &str, size: f32, ink: u32, dark: bool) -> AnyElement {
    let host = Url::parse(address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned));
    let host = host.as_deref().unwrap_or("").trim_start_matches("www.");
    let artwork = match host {
        "github.com" if !dark => Some("github-light.svg"),
        "github.com" => Some("github.svg"),
        "linear.app" => Some("linear.svg"),
        "youtube.com" | "youtu.be" => Some("youtube.svg"),
        "figma.com" => Some("figma.svg"),
        _ => None,
    };
    if let Some(asset) = artwork {
        return embedded(asset)
            .size(px(size))
            .flex_none()
            .into_any_element();
    }
    match host {
        "en.wikipedia.org" | "wikipedia.org" => letter("W", size, 0xffffff, 0x111111),
        "news.ycombinator.com" => letter("Y", size, 0xff6600, 0xffffff),
        "developer.mozilla.org" => letter("M", size, 0x1b1b22, 0x8cb4ff),
        _ => icon("globe", size, ink).flex_none().into_any_element(),
    }
}

fn letter(label: &'static str, size: f32, fill: u32, color: u32) -> AnyElement {
    let letter = div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px((size * 0.28).round()))
        .bg(rgb(fill))
        .text_color(rgb(color))
        .text_size(px((size * 0.66).round()))
        .line_height(px(size))
        .font_weight(FontWeight::BOLD)
        .child(label);
    if label == "W" {
        letter.font_family("Georgia")
    } else {
        letter
    }
    .into_any_element()
}
