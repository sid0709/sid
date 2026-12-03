mod chrome;

#[cfg(target_os = "macos")]
mod dock;
#[cfg(target_os = "macos")]
pub(crate) use dock::sync_dock_icon;

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString, Styled, Svg, px, rgb, svg};

pub(crate) use chrome::{embedded, site_icon};

pub(crate) struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(asset) = agent_home::load_asset(path) {
            return Ok(Some(asset));
        }
        if path == "sid-mark" {
            return Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/sid-mark.svg"
            ))));
        }
        if let Some((_, asset)) = chrome::ASSETS.iter().find(|(name, _)| *name == path) {
            return Ok(Some(Cow::Borrowed(asset)));
        }
        let Some((_, (stroke, artwork))) = SHAPES
            .iter()
            .chain(chrome::SHAPES)
            .find(|(name, _)| *name == path)
        else {
            return Ok(None);
        };
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{artwork}</svg>"#,
        );
        Ok(Some(Cow::Owned(svg.into_bytes())))
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names: Vec<SharedString> = SHAPES
            .iter()
            .chain(chrome::SHAPES)
            .map(|(name, _)| *name)
            .chain(chrome::ASSETS.iter().map(|(name, _)| *name))
            .chain(["sid-mark"])
            .filter(|name| name.starts_with(path))
            .map(SharedString::from)
            .collect();
        names.extend(agent_home::list_assets(path));
        Ok(names)
    }
}

pub(crate) fn icon(name: &'static str, size: f32, color: u32) -> Svg {
    svg()
        .path(name)
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}

pub(crate) fn mark(width: f32) -> Svg {
    icon("sid-mark", width, 0x3d6cf5).h(px(width * 100. / 82.56))
}

const SHAPES: &[(&str, (f32, &str))] = &[
    (
        "home",
        (
            2.6,
            r#"<path d="M4 10.5L12 4l8 6.5V19a1 1 0 0 1-1 1h-4.5v-5.5h-5V20H5a1 1 0 0 1-1-1z"/>"#,
        ),
    ),
    (
        "history",
        (
            2.,
            r#"<path d="M3.5 12a8.5 8.5 0 1 0 2.5-6M3.5 4v4.5H8M12 8v4.5l3 2"/>"#,
        ),
    ),
    (
        "compose",
        (
            2.,
            r#"<path d="M12 4.5H6.5a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2V12M17.8 3.7a1.9 1.9 0 0 1 2.7 2.7L13 13.9l-3.4.8.8-3.4z"/>"#,
        ),
    ),
    (
        "more",
        (
            0.,
            r#"<g fill="black"><circle cx="5.5" cy="12" r="1.7"/><circle cx="12" cy="12" r="1.7"/><circle cx="18.5" cy="12" r="1.7"/></g>"#,
        ),
    ),
    (
        "menu",
        (
            0.,
            r#"<g fill="black"><circle cx="12" cy="5.5" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="12" cy="18.5" r="1.8"/></g>"#,
        ),
    ),
    ("close", (2.3, r#"<path d="M6 6l12 12M18 6L6 18"/>"#)),
    ("check", (2.4, r#"<path d="M7.8 12.3l2.8 2.8 5.6-5.8"/>"#)),
    (
        "copy",
        (
            2.,
            r#"<rect x="8.5" y="8.5" width="11" height="11" rx="2.5"/><path d="M15.5 8.5V6.5a2 2 0 0 0-2-2h-7a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h2"/>"#,
        ),
    ),
    ("external", (2.4, r#"<path d="M8 16L16 8M9.5 8H16v6.5"/>"#)),
    (
        "steps",
        (
            2.,
            r#"<path d="M9 7h11M9 12h11M9 17h11"/><g fill="black"><circle cx="4.8" cy="7" r=".6"/><circle cx="4.8" cy="12" r=".6"/><circle cx="4.8" cy="17" r=".6"/></g>"#,
        ),
    ),
    (
        "document",
        (
            2.,
            r#"<path d="M7 3.5h7l4 4V19a1.5 1.5 0 0 1-1.5 1.5h-9.5A1.5 1.5 0 0 1 5.5 19V5A1.5 1.5 0 0 1 7 3.5zM9 12h6M9 15.5h6"/>"#,
        ),
    ),
    (
        "controls",
        (
            2.,
            r#"<path d="M4 8h9M19 8h1M4 16h3M13 16h7"/><circle cx="16" cy="8" r="2.6"/><circle cx="10" cy="16" r="2.6"/>"#,
        ),
    ),
    (
        "model",
        (
            2.,
            r#"<rect x="6.5" y="6.5" width="11" height="11" rx="2.5"/><path d="M9.5 3.5v3M14.5 3.5v3M9.5 17.5v3M14.5 17.5v3M3.5 9.5h3M3.5 14.5h3M17.5 9.5h3M17.5 14.5h3"/>"#,
        ),
    ),
    (
        "shield",
        (
            2.1,
            r#"<path d="M12 3l7 3v5.6c0 4.4-2.9 7.8-7 9.4-4.1-1.6-7-5-7-9.4V6zM9 12l2.2 2.2L15.2 10"/>"#,
        ),
    ),
    ("down", (3., r#"<path d="M6 9l6 6 6-6"/>"#)),
    ("next", (2.8, r#"<path d="M9 6l6 6-6 6"/>"#)),
    (
        "send",
        (2.6, r#"<path d="M12 18.5V6M6.5 11.5L12 6l5.5 5.5"/>"#),
    ),
    (
        "stop",
        (
            0.,
            r#"<rect x="6" y="6" width="12" height="12" rx="2" fill="black"/>"#,
        ),
    ),
    (
        "agent-cursor",
        (
            0.,
            r#"<path d="M2 1l2 19 5-5 5 8 4-3-5-8 8-1z" fill="black"/>"#,
        ),
    ),
    ("plus", (2.2, r#"<path d="M12 5v14M5 12h14"/>"#)),
    ("back", (2.1, r#"<path d="M15 18l-6-6 6-6"/>"#)),
    ("forward", (2.1, r#"<path d="M9 18l6-6-6-6"/>"#)),
    (
        "reload",
        (
            2.1,
            r#"<path d="M20.5 12a8.5 8.5 0 1 1-2.5-6M20.5 3.5V9H15"/>"#,
        ),
    ),
    (
        "link",
        (
            1.9,
            r#"<path d="M10 13.5a4.5 4.5 0 0 0 6.4 0l3.2-3.2a4.5 4.5 0 0 0-6.4-6.4l-1.4 1.4M14 10.5a4.5 4.5 0 0 0-6.4 0l-3.2 3.2a4.5 4.5 0 0 0 6.4 6.4l1.4-1.4"/>"#,
        ),
    ),
    (
        "star",
        (
            1.9,
            r#"<path d="M12 3.6l2.55 5.2 5.75.84-4.16 4.05.98 5.72L12 16.72 6.88 19.4l.98-5.72L3.7 9.64l5.75-.84z"/>"#,
        ),
    ),
    (
        "extension",
        (
            1.9,
            r#"<path d="M9.5 4.5a2.5 2.5 0 0 1 5 0V6H18a1 1 0 0 1 1 1v3.5h-1.5a2.5 2.5 0 0 0 0 5H19V19a1 1 0 0 1-1 1h-3.5v-1.5a2.5 2.5 0 0 0-5 0V20H6a1 1 0 0 1-1-1v-3.5h1.5a2.5 2.5 0 0 0 0-5H5V7a1 1 0 0 1 1-1h3.5z"/>"#,
        ),
    ),
    (
        "panel",
        (
            1.5,
            r#"<circle cx="12" cy="12" r="10.3"/><path fill="black" stroke="none" d="M12 4.8A7.2 7.2 0 0 1 12 19.2A3.6 7.2 0 0 1 12 4.8Z"/>"#,
        ),
    ),
    (
        "bolt",
        (2., r#"<path d="M13 2.5L5 13h6l-1 8.5L19 11h-6z"/>"#),
    ),
    (
        "search",
        (
            2.,
            r#"<circle cx="10.5" cy="10.5" r="5.5"/><path d="m15 15 4 4"/>"#,
        ),
    ),
    (
        "spinner",
        (
            2.4,
            r#"<path d="M12 3a9 9 0 1 1-9 9" opacity=".28"/><path d="M3 12a9 9 0 0 1 9-9"/>"#,
        ),
    ),
    (
        "question",
        (
            2.,
            r#"<circle cx="12" cy="12" r="9"/><path d="M9 9a3 3 0 1 1 3 3v1.5M12 17h.01"/>"#,
        ),
    ),
    ("pause", (2.5, r#"<path d="M9 6v12m6-12v12"/>"#)),
    (
        "key",
        (
            2.,
            r#"<circle cx="8" cy="10" r="4"/><path d="m11 13 7 7 2-2-2-2 1-1"/>"#,
        ),
    ),
    (
        "trash",
        (
            2.,
            r#"<path d="M5 6h14m-12 0 1 14h8l1-14M9 6V4h6v2m-5 3v8m4-8v8"/>"#,
        ),
    ),
];

pub(crate) fn web_icon(name: &str, size: u8) -> String {
    let (stroke, shape) = SHAPES
        .iter()
        .chain(chrome::SHAPES)
        .find_map(|(key, shape)| (*key == name).then_some(*shape))
        .unwrap_or_else(|| {
            let shape = match name {
                "theme" => r#"<circle cx="12" cy="12" r="8"/><path d="M12 4a8 8 0 0 1 0 16z" fill="currentColor"/>"#,
                "video" => r#"<rect x="3" y="6" width="13" height="12" rx="2"/><path d="m16 10 5-3v10l-5-3"/>"#,
                "mic" => r#"<rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0m-7 7v3"/>"#,
                "chevron-down" => r#"<path d="m7 10 5 5 5-5"/>"#,
                "chevron-right" => r#"<path d="m10 6 6 6-6 6"/>"#,
                _ => r#"<circle cx="12" cy="12" r="8"/>"#,
            };
            (1.65, shape)
        });
    format!(
        r#"<svg aria-hidden="true" width="{size}" height="{size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round">{shape}</svg>"#,
    )
}
