//! The icon of a site that has no favicon of its own to show: its artwork where Sid has it, a
//! letter on a tile otherwise, and the app's own glyphs for its own pages.

use gpui::{AnyElement, FontWeight, Styled, div, prelude::*, px, rgb};
use url::Url;

use super::{chrome::embedded, icon};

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
        _ if host.chars().next().is_some_and(char::is_alphabetic) => host_tile(host, size, dark),
        _ => icon("globe", size, ink).flex_none().into_any_element(),
    }
}

/// The first letter of a site's name and the tone its name decides, for a tile: the same site is
/// always the same color.
pub(crate) fn site_tone(address: &str, dark: bool) -> (char, design_tokens::Tone) {
    let host = Url::parse(address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| address.to_owned());
    tone_of(host.trim_start_matches("www."), dark)
}

fn tone_of(host: &str, dark: bool) -> (char, design_tokens::Tone) {
    use design_tokens::Hue::{Blue, Cyan, Green, Pink, Purple, Red, Yellow};
    const HUES: [design_tokens::Hue; 7] = [Blue, Red, Yellow, Green, Pink, Purple, Cyan];
    let hash = host.bytes().fold(7_u32, |hash, byte| {
        hash.wrapping_mul(31).wrapping_add(u32::from(byte))
    });
    let letter = host
        .chars()
        .next()
        .map_or('?', |first| first.to_ascii_uppercase());
    (letter, HUES[hash as usize % HUES.len()].tone(dark))
}

/// The first letter of a site's name on a tile whose color the name decides, for a site whose own
/// icon is not here (yet).
fn host_tile(host: &str, size: f32, dark: bool) -> AnyElement {
    let (letter, tone) = tone_of(host, dark);
    div()
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px((size * 0.25).round()))
        .bg(tone.tray)
        .text_color(tone.ink)
        .text_size(px((size * 0.62).round()))
        .line_height(px(size))
        .font_weight(FontWeight::BOLD)
        .child(letter.to_string())
        .into_any_element()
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
