use gpui::{
    AnyElement, FontWeight, ImageSource, Img, Resource, Styled, div, img, prelude::*, px, rgb,
};
use url::Url;

use super::icon;

pub(super) const ASSETS: &[(&str, &[u8])] = &[
    (
        "setup-orbits",
        include_bytes!("../../assets/onboarding/orbits.svg"),
    ),
    (
        "setup-stars",
        include_bytes!("../../assets/onboarding/stars.svg"),
    ),
    (
        "setup-transfer",
        include_bytes!("../../assets/onboarding/transfer.svg"),
    ),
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
        "popover-tip",
        (
            0.,
            r#"<path fill="black" d="M0 11.5C5 11.5 7.5 1 12 1S19 11.5 24 11.5V15H0Z"/>"#,
        ),
    ),
    (
        "popover-tip-outline",
        (
            1.,
            r#"<path d="M.5 11.5C5 11.5 7.5 1 12 1S19 11.5 23.5 11.5"/>"#,
        ),
    ),
    (
        "popover-tip-down",
        (
            0.,
            r#"<path fill="black" d="M0 12.5C5 12.5 7.5 23 12 23S19 12.5 24 12.5V9H0Z"/>"#,
        ),
    ),
    (
        "popover-tip-down-outline",
        (
            1.,
            r#"<path d="M.5 12.5C5 12.5 7.5 23 12 23S19 12.5 23.5 12.5"/>"#,
        ),
    ),
    (
        "pencil",
        (
            1.8,
            r#"<path d="m4 20 1.2-4.8L16.8 3.6a1.8 1.8 0 0 1 2.6 0l1 1a1.8 1.8 0 0 1 0 2.6L8.8 18.8 4 20zM15 5.4l3.6 3.6"/>"#,
        ),
    ),
    (
        "guest-fill",
        (
            0.,
            r#"<g fill="black"><circle cx="12" cy="6.8" r="4"/><path d="M3.5 20.5c0-4.5 3.8-7.5 8.5-7.5s8.5 3 8.5 7.5c0 .7-.6 1.2-1.3 1.2H4.8c-.7 0-1.3-.5-1.3-1.2z"/></g>"#,
        ),
    ),
    (
        "eye-off-fill",
        (
            0.,
            r#"<path fill="black" d="M21.8 12c-1.4-2.5-5.2-6.6-9.8-6.6-1.1 0-2.2.2-3.2.6l2.3 2.3a3.8 3.8 0 0 1 4.6 4.6l2.4 2.4a17 17 0 0 0 3.7-3.3zM2.2 12c1.4 2.5 5.2 6.6 9.8 6.6 1.6 0 3.2-.5 4.6-1.3l-2.1-2.1a4 4 0 0 1-5.6-5.6L6.8 7.5A17.5 17.5 0 0 0 2.2 12z"/><path stroke="black" stroke-width="2" d="m3.4 3.4 17.2 17.2"/>"#,
        ),
    ),
    (
        "guest",
        (
            1.7,
            r#"<rect x="4" y="4" width="16" height="16" rx="2"/><circle cx="12" cy="10" r="2.5"/><path d="M7 20v-1a5 5 0 0 1 10 0v1"/>"#,
        ),
    ),
    (
        "people",
        (
            1.7,
            r#"<circle cx="15.5" cy="7" r="3"/><path d="M9 20v-1a6.5 6.5 0 0 1 13 0v1zM8.5 5a2.5 2.5 0 1 0 0 5M7 14a4.5 4.5 0 0 0-5 4.5V20h4"/>"#,
        ),
    ),
    (
        "import",
        (
            1.8,
            r#"<path d="M12 3v12m-4-4 4 4 4-4M7 9H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-8a2 2 0 0 0-2-2h-1"/>"#,
        ),
    ),
    (
        "plus-square",
        (
            1.8,
            r#"<rect x="4.5" y="4.5" width="15" height="15" rx="2"/><path d="M12 8.5v7m-3.5-3.5h7"/>"#,
        ),
    ),
    (
        "window-plus",
        (
            1.7,
            r#"<path d="M3 12V6a2 2 0 0 1 2-2h15a2 2 0 0 1 2 2v11a2 2 0 0 1-2 2h-9M6.5 7h.1M9.5 7h.1M12.5 7h.1"/><circle cx="5.5" cy="17.5" r="4"/><path d="M5.5 15.5v4m-2-2h4"/>"#,
        ),
    ),
    (
        "eye-off",
        (
            1.8,
            r#"<path d="m3 3 18 18M10.6 10.6a2 2 0 0 0 2.8 2.8M9.6 5.3a12 12 0 0 1 2.4-.3c6 0 10.5 7 10.5 7a15 15 0 0 1-3.4 3.8M6.2 6.8A16 16 0 0 0 1.5 12S6 19 12 19a10 10 0 0 0 4.5-1.2"/>"#,
        ),
    ),
    (
        "zoom",
        (
            1.7,
            r#"<circle cx="10" cy="10" r="6"/><path d="m14.5 14.5 5.5 5.5M10 7v6m-3-3h6"/>"#,
        ),
    ),
    (
        "shield-off",
        (
            1.9,
            r#"<path d="m3 3 18 18M5.1 7v4.7c0 4.3 2.9 7.6 6.9 9.3a16 16 0 0 0 4.5-2.8M9 4.3l3-1.3 7 3v5.7c0 1.2-.2 2.3-.6 3.4"/>"#,
        ),
    ),
    ("minus", (2., r#"<path d="M5 12h14"/>"#)),
    (
        "expand",
        (1.8, r#"<path d="M9 4H4v5m0-5 6 6m5 10h5v-5m0 5-6-6"/>"#),
    ),
    (
        "document-search",
        (
            1.7,
            r#"<path d="M16 9V5a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h4M7 7h6m-6 4h3"/><circle cx="15.5" cy="15.5" r="3.5"/><path d="m18 18 3 3"/>"#,
        ),
    ),
    (
        "translate",
        (
            1.7,
            r#"<path d="M5 4h14a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-8l-4 4v-4H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM8.5 14l3.5-7 3.5 7m-5.5-2.5h4"/>"#,
        ),
    ),
    (
        "printer",
        (
            1.7,
            r#"<path d="M6 8V3h12v5M6 18H4a2 2 0 0 1-2-2v-6a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v6a2 2 0 0 1-2 2h-2M6 14h12v7H6zm11-3h2"/>"#,
        ),
    ),
    (
        "bookmarks-stack",
        (
            1.7,
            r#"<path d="M15 3H5a2 2 0 0 0-2 2v10M8 6h12a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1H8a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1zM14 9l1.2 2.7 3 .3-2.2 2 .6 3-2.6-1.5-2.6 1.5.6-3-2.2-2 3-.3z"/>"#,
        ),
    ),
    (
        "download-circle",
        (
            1.7,
            r#"<circle cx="12" cy="12" r="9"/><path d="M12 7.5v9m-3.5-3.5 3.5 3.5 3.5-3.5"/>"#,
        ),
    ),
    (
        "reading-list",
        (
            1.7,
            r#"<rect x="2.5" y="4.5" width="19" height="15" rx="2"/><path d="M6 8h.5M10 8h8M6 12h.5M10 12h8M6 16h.5M10 16h8"/>"#,
        ),
    ),
    (
        "columns",
        (
            1.7,
            r#"<rect x="2.5" y="4.5" width="19" height="15" rx="2"/><path d="M9 4.5v15m6-15v15"/>"#,
        ),
    ),
    (
        "top-tabs",
        (
            1.7,
            r#"<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><path d="M3 9h18"/>"#,
        ),
    ),
    (
        "info",
        (
            1.7,
            r#"<circle cx="12" cy="12" r="9"/><path d="M12 7.5h.01M10.5 11h1.5v5m-2 0h4"/>"#,
        ),
    ),
    (
        "gear",
        (
            1.7,
            r#"<path d="m10 3-.5 2.5-2 .9-2.2-1.2-2 2 1.2 2.2-.9 2L1 12l.6 2.4 2.6.5 1 1.8L4 19l2 2 2.4-1.2 2 .8.6 2.4h2.7l.6-2.5 1.9-.8 2.3 1.2 2-2-1.2-2.3.8-1.9 2.5-.6v-2.8l-2.6-.6-.8-1.9 1.2-2.3-2-2-2.3 1.2-2-.8L13.5 3z" transform="translate(1 0) scale(.91)"/><circle cx="12" cy="12" r="3"/>"#,
        ),
    ),
    (
        "rail",
        (
            1.8,
            r#"<rect x="3" y="4.5" width="18" height="15" rx="2.5"/><path d="M9 4.5v15"/>"#,
        ),
    ),
    // The sidebar of vertical tabs: its button points to where the sidebar goes, a chevron
    // toward the lines to widen it and the other way to narrow it.
    (
        "tab-expand",
        (
            1.8,
            r#"<path d="m5 8 4 4-4 4"/><path d="M13 6.5h7M13 12h7M13 17.5h7"/>"#,
        ),
    ),
    (
        "tab-collapse",
        (
            1.8,
            r#"<path d="M4 6.5h7M4 12h7M4 17.5h7"/><path d="m19 8-4 4 4 4"/>"#,
        ),
    ),
    (
        "tab-groups",
        (
            1.8,
            r#"<rect x="4" y="4" width="6.5" height="6.5" rx="1.6"/><rect x="13.5" y="4" width="6.5" height="6.5" rx="1.6"/><rect x="4" y="13.5" width="6.5" height="6.5" rx="1.6"/><rect x="13.5" y="13.5" width="6.5" height="6.5" rx="1.6"/>"#,
        ),
    ),
    (
        "tab-search",
        (
            1.8,
            r#"<path d="M3.5 6.5h16M3.5 11.5h6M3.5 17.5h6.5"/><circle cx="15.5" cy="14" r="3.5"/><path d="m18.2 16.7 2.6 2.6"/>"#,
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
            r#"<path fill="black" stroke-width="2" d="M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z"/>"#,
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
    // What a site can ask a person for, as the panel of a site lists it.
    (
        "camera",
        (
            1.8,
            r#"<rect x="3" y="6.5" width="12.5" height="11" rx="2.5"/><path d="m15.5 10.5 5-3v9l-5-3z"/>"#,
        ),
    ),
    (
        "location",
        (
            1.8,
            r#"<path d="M12 21s7-6.2 7-11.5a7 7 0 0 0-14 0C5 14.8 12 21 12 21z"/><circle cx="12" cy="9.5" r="2.5"/>"#,
        ),
    ),
    (
        "bell",
        (
            1.8,
            r#"<path d="M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 2h-15zM10 21h4"/>"#,
        ),
    ),
    (
        "cookie",
        (
            1.8,
            r#"<path d="M12 3a9 9 0 1 0 9 9 3.5 3.5 0 0 1-4.5-4.5A3.5 3.5 0 0 1 12 3zM8.5 9h.01M8 14.5h.01M13 13.5h.01M12 17.5h.01"/>"#,
        ),
    ),
];

pub(crate) fn embedded(asset: &'static str) -> Img {
    img(ImageSource::Resource(Resource::Embedded(asset.into())))
}

pub(crate) fn site_icon(address: &str, size: f32, ink: u32, dark: bool) -> AnyElement {
    if let Some(route) = browser_core::route(address)
        && let browser_core::Route::Page(page) = route
    {
        let glyph = match (page.host.as_str(), page.path.as_str()) {
            ("settings", "extensions") => "extension",
            ("settings", "bookmarks") | ("bookmarks", _) => "bookmark",
            ("settings", "history") | ("history", _) => "history",
            ("settings", "downloads/history") | ("downloads", _) => "download-circle",
            ("settings", _) => "gear",
            _ => "globe",
        };
        return icon(glyph, size, ink).into_any_element();
    }
    // A page of the app itself that has no glyph of its own above (`chrome://extensions`, which
    // Chromium makes and Sid shows as `sid://extensions`) wears Sid's mark, never a globe.
    if is_internal_address(address) {
        return icon("sid-mark", size, ink).flex_none().into_any_element();
    }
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

/// Whether `address` is one of the app's own pages: `sid://` and the `chrome://` names that
/// Sid shows as its own, but not the start page or `about:blank`.
fn is_internal_address(address: &str) -> bool {
    let Some((scheme, rest)) = address.split_once(':') else {
        return false;
    };
    match scheme.to_ascii_lowercase().as_str() {
        "sid" | "chrome" | "chrome-untrusted" | "devtools" => {
            !rest.trim_start_matches('/').is_empty()
        }
        _ => false,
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

#[cfg(test)]
mod tests {
    use super::is_internal_address;

    #[test]
    fn the_apps_own_pages_are_told_from_the_web() {
        for address in [
            "chrome://extensions/",
            "sid://extensions",
            "chrome://extensions/?id=a",
        ] {
            assert!(is_internal_address(address), "{address}");
        }
        for address in [
            "https://chromewebstore.google.com/",
            "about:blank",
            "sid://",
            "",
        ] {
            assert!(!is_internal_address(address), "{address}");
        }
    }
}
