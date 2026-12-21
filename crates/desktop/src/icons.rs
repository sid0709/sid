mod chrome;
mod kept;
mod menu;
mod privacy;
mod site;
mod strip;

#[cfg(target_os = "macos")]
mod dock;
#[cfg(target_os = "macos")]
pub(crate) use dock::sync_dock_icon;

use std::borrow::Cow;

use gpui::{AssetSource, Result, SharedString, Styled, Svg, px, rgb, svg};

pub(crate) use chrome::embedded;
pub(crate) use kept::{
    KeptIcons, bookmark_keys as bookmark_icon_keys, bring as bring_site_icons,
    decode as decode_favicon, keep_sent as keep_sent_icons, read_kept as kept_icon,
};
pub(crate) use site::{site_icon, site_tone};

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
        // The start page's light, made for its theme and colorway.
        if let Some(svg) = crate::viewport::start_asset(path) {
            return Ok(Some(Cow::Owned(svg.into_bytes())));
        }
        // The icons the parts of `design_ui` draw, which come with them.
        if let Some(svg) = path.strip_prefix("ui/").and_then(design_ui::glyph) {
            return Ok(Some(Cow::Owned(svg.into_bytes())));
        }
        // The icons of Settings drawn in GPUI: the canvas's own where it draws one, else the
        // page's.
        if let Some(name) = path.strip_prefix("settings/") {
            let svg = crate::viewport::native_settings::glyph(name).unwrap_or_else(|| {
                crate::viewport::native_settings::icon(name, 24, 1.9).replacen(
                    "<svg ",
                    r#"<svg xmlns="http://www.w3.org/2000/svg" "#,
                    1,
                )
            });
            return Ok(Some(Cow::Owned(svg.into_bytes())));
        }
        let Some((_, (stroke, artwork))) = SHAPES
            .iter()
            .chain(chrome::SHAPES)
            .chain(privacy::SHAPES)
            .chain(strip::SHAPES)
            .chain(menu::SHAPES)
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
            .chain(privacy::SHAPES)
            .chain(strip::SHAPES)
            .chain(menu::SHAPES)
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
    icon("sid-mark", width, 0x3d6cf5)
}

const SHAPES: &[(&str, (f32, &str))] = &[
    (
        "setup-tabs-side",
        (
            1.8,
            r#"<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M9 5v14"/>"#,
        ),
    ),
    (
        "setup-tabs-top",
        (
            1.8,
            r#"<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M3 10h18"/>"#,
        ),
    ),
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
        "mic",
        (
            2.,
            r#"<rect x="9" y="3" width="6" height="12" rx="3"/><path d="M5 11v1a7 7 0 0 0 14 0v-1M12 19v3"/>"#,
        ),
    ),
    (
        "copy",
        (
            2.,
            r#"<rect x="8.5" y="8.5" width="11" height="11" rx="2.5"/><path d="M15.5 8.5V6.5a2 2 0 0 0-2-2h-7a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h2"/>"#,
        ),
    ),
    (
        "timer",
        (
            2.,
            r#"<circle cx="12" cy="13.5" r="7.5"/><path d="M12 9.5v4l2.5 1.5M9.5 3.5h5"/>"#,
        ),
    ),
    ("external", (2.4, r#"<path d="M8 16L16 8M9.5 8H16v6.5"/>"#)),
    (
        "arrow-up-right-bold",
        (3., r#"<path d="M5.9 18.1L17.6 6.4M8.4 5.9h9.7v9.7"/>"#),
    ),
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
        (2.8, r#"<path d="M12 20.3V4M5.2 10.4L12 3.7l6.8 6.7"/>"#),
    ),
    (
        "chevron-small",
        (2.2, r#"<path d="M6.1 9.05L12 14.95l5.9-5.9"/>"#),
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
            r#"<path d="M2.3 6.5C1.6 4.1 3.4 1.6 5.8 2.2L20.3 7.6C23.1 8.7 23.3 13.1 19.8 13.8C16.7 14.4 14 15.4 12.5 19.2C11.3 22.7 7.9 22.7 7.1 20.5Z" fill="black"/>"#,
        ),
    ),
    ("plus", (2.2, r#"<path d="M12 5v14M5 12h14"/>"#)),
    // The canvas's own artwork for the buttons of the toolbar.
    ("back", (2., r#"<path d="M15 5l-7 7 7 7"/>"#)),
    ("forward", (2., r#"<path d="M9 5l7 7-7 7"/>"#)),
    // Back and Forward of the toolbar: arrows with a shaft, as browsers draw them, where the
    // chevrons above stay for going back inside a menu.
    (
        "arrow-back",
        (2., r#"<path d="M19.5 12h-15M11 5.5 4.5 12l6.5 6.5"/>"#),
    ),
    (
        "arrow-forward",
        (2., r#"<path d="M4.5 12h15M13 5.5l6.5 6.5-6.5 6.5"/>"#),
    ),
    // The shields' button, an outline like the extensions' puzzle beside it: the guard with its
    // check while it blocks on the site, and struck through while it does not.
    (
        "guard",
        (
            1.9,
            r#"<path d="M12 3l7 3v5c0 4.5-3 8-7 10-4-2-7-5.5-7-10V6z"/><path d="M9 12l2 2 4-4"/>"#,
        ),
    ),
    (
        "guard-off",
        (
            1.9,
            r#"<path d="M3 3l18 18M5 7.6V11c0 4.5 3 8 7 10a15 15 0 0 0 4.4-3.1M9.2 4.2 12 3l7 3v5c0 1.3-.3 2.6-.7 3.7"/>"#,
        ),
    ),
    (
        "reload",
        (
            2.,
            r#"<path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3"/><path d="M19.5 4.5v4h-4"/>"#,
        ),
    ),
    (
        "link",
        (
            2.,
            r#"<path d="M10 14a4 4 0 0 0 5.66 0l3-3a4 4 0 0 0-5.66-5.66l-1 1"/><path d="M14 10a4 4 0 0 0-5.66 0l-3 3a4 4 0 0 0 5.66 5.66l1-1"/>"#,
        ),
    ),
    (
        "star",
        (
            2.,
            r#"<path d="M12 3.6l2.6 5.3 5.8.8-4.2 4.1 1 5.8L12 16.9l-5.2 2.7 1-5.8-4.2-4.1 5.8-.8z"/>"#,
        ),
    ),
    (
        "extension",
        (
            1.9,
            r#"<path d="M9 4.5a2 2 0 1 1 4 0V6h3.5a1.5 1.5 0 0 1 1.5 1.5V11h1.5a2 2 0 1 1 0 4H18v3.5a1.5 1.5 0 0 1-1.5 1.5H13v-1.5a2 2 0 1 0-4 0V20H5.5A1.5 1.5 0 0 1 4 18.5V15h1.5a2 2 0 1 0 0-4H4V7.5A1.5 1.5 0 0 1 5.5 6H9z"/>"#,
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
    // The arc that turns round a loading tab's icon, clear of the icon at a ring 6 px wider than it.
    (
        "loading-arc",
        (2., r#"<path d="M12 1.2a10.8 10.8 0 0 1 10.8 10.8"/>"#),
    ),
    (
        "question",
        (
            2.,
            r#"<circle cx="12" cy="12" r="9"/><path d="M9 9a3 3 0 1 1 3 3v1.5M12 17h.01"/>"#,
        ),
    ),
    ("pause", (2.5, r#"<path d="M9 6v12m6-12v12"/>"#)),
    ("play", (2.2, r#"<path d="M8 5.5v13l10-6.5z"/>"#)),
    (
        "media",
        (
            2.,
            r#"<path d="M9 18V6l10-2v12"/><circle cx="6.5" cy="18" r="2.5"/><circle cx="16.5" cy="16" r="2.5"/>"#,
        ),
    ),
    (
        "lock-fill",
        (
            0.,
            r#"<path fill="black" fill-rule="evenodd" d="M7.2 10V8a4.8 4.8 0 0 1 9.6 0v2h.4A1.8 1.8 0 0 1 19 11.8v7.4a1.8 1.8 0 0 1-1.8 1.8H6.8A1.8 1.8 0 0 1 5 19.2v-7.4A1.8 1.8 0 0 1 6.8 10zm2.2 0h5.2V8a2.6 2.6 0 0 0-5.2 0z"/>"#,
        ),
    ),
    (
        "question-bubble",
        (
            1.7,
            r#"<path d="M6 2.8h11.4a3.8 3.8 0 0 1 3.8 3.8v6.1a3.8 3.8 0 0 1-3.8 3.8h-4.7l-5.2 4.3v-4.3H6a3.8 3.8 0 0 1-3.8-3.8V6.6A3.8 3.8 0 0 1 6 2.8z"/><path d="M9.5 8a2.2 2.2 0 1 1 3 2.1c-.5.2-.8.6-.8 1.1v.4M11.7 13.4h.01"/>"#,
        ),
    ),
    (
        "check-circle-fill",
        (
            0.,
            r#"<path fill="black" fill-rule="evenodd" d="M12 2.5a9.5 9.5 0 1 1 0 19 9.5 9.5 0 0 1 0-19zm4.1 6.3-5.5 5.6-2.7-2.7-1.5 1.5 4.2 4.2 7-7.1z"/>"#,
        ),
    ),
    ("tick", (3.4, r#"<path d="M5.5 12.5l4.2 4.2 8.8-9"/>"#)),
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
    (
        "sliders",
        (
            1.92,
            r#"<path d="M2.4 5.7h9.7M19.2 5.7h2.4M2.4 12h2.3M11.9 12h9.7M2.4 18.3h9.7M19.2 18.3h2.4"/><g stroke-width="1.36"><rect x="12.8" y="3.86" width="5.68" height="3.68" rx="1.84"/><rect x="5.44" y="10.16" width="5.68" height="3.68" rx="1.84"/><rect x="12.8" y="16.46" width="5.68" height="3.68" rx="1.84"/></g>"#,
        ),
    ),
    (
        "cpu",
        (
            1.57,
            r#"<rect x="4.65" y="4.65" width="14.7" height="14.7" rx=".9"/><rect x="8.35" y="8.35" width="7.3" height="7.3" rx=".5" stroke-width="1.3"/><path d="M8.7 2.8v1.8M12 2.8v1.8M15.3 2.8v1.8M8.7 19.4v1.8M12 19.4v1.8M15.3 19.4v1.8M2.8 8.7h1.8M2.8 12h1.8M2.8 15.3h1.8M19.4 8.7h1.8M19.4 12h1.8M19.4 15.3h1.8"/>"#,
        ),
    ),
    (
        "shield-check-fill",
        (
            0.,
            r#"<path fill="black" fill-rule="evenodd" d="M12 2.2l7.35 2.5q.82.35.82 1.3v7.9c0 3.1-2.27 5-8.17 7.95-5.9-2.95-8.17-4.85-8.17-7.95V6q0-.95.82-1.3zM7.33 12.74a.83.83 0 0 1 1.3-1.02l2.06 2.61 4.45-6.8a.83.83 0 0 1 1.38.9l-5.71 8.72z"/>"#,
        ),
    ),
    (
        "bolt-fill",
        (
            0.,
            r#"<path fill="black" d="M14.95 1.1l-2.3 9.05h6.18L9.05 22.9l2.12-8.96h-6z"/>"#,
        ),
    ),
    (
        "key-fill",
        (
            0.,
            r#"<path fill="black" fill-rule="evenodd" d="M9.8 12.4a6.07 6.07 0 1 1 4.25.05v.75l1.9 1.85q.4.4 0 .8l-2.05 2.1 1.55 1.95q.4.45 0 .9l-2.6 2.6q-.65.6-1.3 0L9.8 21.65zM12 3.2a1.57 1.57 0 1 0 0 3.14 1.57 1.57 0 0 0 0-3.14z"/>"#,
        ),
    ),
    (
        "warning-fill",
        (
            0.,
            r#"<path fill="black" fill-rule="evenodd" d="M12 3.2c.7 0 1.3.4 1.6 1l8 14c.6 1.2-.2 2.6-1.6 2.6H4c-1.4 0-2.2-1.4-1.6-2.6l8-14c.3-.6.9-1 1.6-1zM10.9 9v6h2.2V9zm1.1 7.4a1.3 1.3 0 1 0 0 2.6 1.3 1.3 0 0 0 0-2.6z"/>"#,
        ),
    ),
    (
        "warning",
        (
            1.8,
            r#"<path d="M12 4.2l8.6 15H3.4z"/><path d="M12 10v4.2M12 16.9v.01"/>"#,
        ),
    ),
    (
        "textformat",
        (
            1.6,
            r#"<path d="M3 18l4.8-12L12.6 18M4.7 14h6.2"/><path d="M15 11.2c.6-.8 1.5-1.2 2.7-1.2 1.8 0 2.8 1 2.8 2.7V18M20.5 13.8c-.6-.3-1.6-.4-2.5-.4-1.9 0-3.1.8-3.1 2.3 0 1.4 1.1 2.3 2.6 2.3 1.5 0 3-.9 3-2.6"/>"#,
        ),
    ),
    (
        "photo",
        (
            1.6,
            r#"<g transform="translate(.66 .66) scale(.945)"><rect x="3" y="5" width="18" height="14" rx="2.2"/><circle cx="8.2" cy="9.7" r="1.55" fill="black" stroke="none"/><path fill="black" stroke="none" d="M3.4 16.6l3.6-3.4c.5-.5 1.2-.5 1.7 0l1.4 1.3 4-3.8c.5-.5 1.3-.5 1.8 0l4.7 4.5v2.4a1.4 1.4 0 0 1-1.4 1.4H4.8a1.4 1.4 0 0 1-1.4-1.4z"/></g>"#,
        ),
    ),
    (
        "doc-blank",
        (
            1.6,
            r#"<g transform="translate(1.15 1.2) scale(.9)"><path d="M6 3.5h7.5l5 5V19a1.5 1.5 0 0 1-1.5 1.5H6A1.5 1.5 0 0 1 4.5 19V5A1.5 1.5 0 0 1 6 3.5z"/><path d="M13.5 3.7v4.8h4.8"/></g>"#,
        ),
    ),
    (
        "waveform",
        (
            1.6,
            r#"<path d="M3.5 10v4M7.5 7v10M12 4v16M16.5 8v8M20.5 10.5v3"/>"#,
        ),
    ),
    (
        "film",
        (
            1.6,
            r#"<rect x="4" y="4" width="16" height="16" rx="2.5"/><path d="M8 4v16M16 4v16M4 9h4M4 15h4M16 9h4M16 15h4M8 12h8"/>"#,
        ),
    ),
    (
        "search-field",
        (
            1.7,
            r#"<circle cx="10.4" cy="10.7" r="6.8"/><path stroke-width="2.3" d="M15.6 16l4.5 4.6"/>"#,
        ),
    ),
    (
        "refresh-list",
        (
            1.35,
            r#"<path d="M15.4 6.8h-3.1a6.9 6.9 0 1 0 6.9 6.9M11.4 3.1l4.5 3.8-4.2 4"/>"#,
        ),
    ),
    (
        "keyboard",
        (
            1.25,
            r#"<rect x="4.6" y="7.6" width="14.8" height="8.8" rx="1.5"/><path fill="black" stroke="none" d="M6.5 9h1v1.5h-1zM8.5 9h1v1.5h-1zM10.5 9h1v1.5h-1zM12.5 9h1v1.5h-1zM14.5 9h1v1.5h-1zM16.5 9h1v1.5h-1zM6.5 11.5h1v1h-1zM8.5 11.5h1v1h-1zM10.5 11.5h1v1h-1zM12.5 11.5h1v1h-1zM14.5 11.5h1v1h-1zM16.5 11.5h1v1h-1zM6.5 13.5h1v1h-1zM8.5 13.5h7v1h-7zM16.5 13.5h1v1h-1z"/>"#,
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
