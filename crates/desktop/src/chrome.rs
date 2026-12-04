pub(crate) mod bookmarks;
pub(crate) mod motion;
pub(crate) mod popup;
pub(crate) mod tabs;

use std::time::{Duration, Instant};

use gpui::{BoxShadow, Div, Stateful, div, point, prelude::*, px, rgb, rgba};

use crate::{
    app::WindowProfile,
    icons::icon,
    lively::{DARK, LIGHT, Palette},
};

pub(crate) const GUTTER: f32 = 8.;
pub(crate) const TABS_WIDTH: f32 = 248.;
pub(crate) const PRIVATE_BADGE_WIDTH: f32 = 26.;
pub(crate) const WORKSPACES: [(&str, &str, u32); 3] = [
    ("Main", "home", 0x7a5af8),
    ("Engineering", "code", 0x3d6cf5),
    ("UI Research", "research", 0x0b7a6f),
];

pub(crate) fn palette(light: bool) -> Palette {
    if light {
        Palette {
            wash: 0xebebeb,
            ..LIGHT
        }
    } else {
        Palette {
            plate: 0x222226,
            wash: 0x26262b,
            line: 0x2e2e33,
            outline: 0x36363c,
            subtle: 0x8e8e96,
            ..DARK
        }
    }
}

pub(crate) fn private_badge(kind: WindowProfile, palette: Palette) -> Stateful<Div> {
    let (glyph, help) = if matches!(kind, WindowProfile::Guest) {
        (
            "guest-fill",
            "Guest: no profile's sign-ins, history or bookmarks are here, and nothing this window visits is kept",
        )
    } else {
        (
            "eye-off-fill",
            "Incognito: nothing this window visits is kept, and its cookies go when it closes",
        )
    };
    div()
        .id("private-window-badge")
        .w(px(PRIVATE_BADGE_WIDTH))
        .h(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(rgb(palette.surface))
        .child(icon(glyph, 12., palette.ink))
        .tooltip(crate::sidebar::composer::tip(help, palette))
}

pub(crate) fn workspace_style(index: usize) -> (&'static str, u32) {
    let (_, glyph, color) = WORKSPACES[index % WORKSPACES.len()];
    (glyph, color)
}

pub(crate) fn canvas(palette: Palette, workspace: usize) -> gpui::Rgba {
    let tone = gpui::rgb(workspace_style(workspace).1);
    let base = gpui::rgb(palette.canvas);
    let alpha = if palette.dark { 0.07 } else { 0.04 };
    gpui::Rgba {
        r: base.r + (tone.r - base.r) * alpha,
        g: base.g + (tone.g - base.g) * alpha,
        b: base.b + (tone.b - base.b) * alpha,
        a: 1.,
    }
}

pub(crate) fn accent(palette: Palette) -> u32 {
    palette.accent.unwrap_or(if palette.dark {
        0x8faaff
    } else {
        crate::lively::ACCENT
    })
}

pub(crate) fn shadow(y: f32, blur: f32, color: u32) -> BoxShadow {
    BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
    }
}

pub(crate) fn drag_region(width: f32) -> Div {
    div()
        .w(px(width))
        .h_full()
        .flex_none()
        .window_control_area(gpui::WindowControlArea::Drag)
}

pub(crate) fn window_inset(window: &gpui::Window) -> f32 {
    if cfg!(target_os = "macos") && !window.is_fullscreen() {
        78.
    } else {
        0.
    }
}

#[derive(Default)]
pub(crate) struct RailMotion {
    change: Option<(Instant, f32)>,
}

impl RailMotion {
    pub(crate) fn begin(&mut self, visible: bool) {
        self.change = Some((Instant::now(), self.width(visible).0));
    }

    pub(crate) fn width(&self, visible: bool) -> (f32, bool) {
        let target = if visible { TABS_WIDTH } else { 0. };
        let Some((start, from)) = self.change else {
            return (target, false);
        };
        let elapsed = start.elapsed().as_secs_f32() / Duration::from_millis(220).as_secs_f32();
        if elapsed >= 1. {
            return (target, false);
        }
        (from + (target - from) * (1. - (1. - elapsed).powi(4)), true)
    }
}
