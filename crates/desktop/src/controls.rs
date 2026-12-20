//! Lively's controls as the blocker's and the proxy's cards use them: the switch, the
//! button, a row to press, a field, a choice among a few, and the tones they are drawn in.

use design_tokens::radius;
use std::sync::Arc;

use gpui::{
    BoxShadow, Div, ElementId, Font, FontFeatures, FontStyle, FontWeight, SharedString, Stateful,
    div, point, prelude::*, px, rgb, rgba,
};

use crate::{chrome, icons::icon, lively::Palette};

/// Lively's colors in the window's light or dark.
#[derive(Clone, Copy)]
pub(crate) struct Tones {
    pub(crate) ink: u32,
    pub(crate) ink_secondary: u32,
    pub(crate) ink_tertiary: u32,
    pub(crate) raised: u32,
    pub(crate) wash: u32,
    pub(crate) hover: u32,
    pub(crate) pressed: u32,
    pub(crate) hairline: u32,
    pub(crate) control_line: u32,
    pub(crate) accent: u32,
    pub(crate) accent_fill: u32,
    pub(crate) mint: u32,
    pub(crate) amber: u32,
    pub(crate) track: u32,
    pub(crate) thumb: u32,
    pub(crate) dark: bool,
}

impl Tones {
    pub(crate) fn of(palette: Palette) -> Self {
        let accent = chrome::accent(palette);
        let accent_fill = palette.accent.unwrap_or(crate::lively::ACCENT);
        if palette.dark {
            Self {
                ink: 0xf4f4f5,
                ink_secondary: 0xa1a1aa,
                ink_tertiary: 0x909098,
                raised: 0x2a2a2f,
                wash: 0x3a3a40,
                hover: 0x26262b,
                pressed: 0x303035,
                hairline: 0x2e2e33,
                control_line: 0x46464d,
                accent,
                accent_fill,
                mint: 0x86d1a4,
                amber: 0xf2b866,
                track: 0x2e2e33,
                thumb: 0x46464d,
                dark: true,
            }
        } else {
            Self {
                ink: 0x222222,
                ink_secondary: 0x6a6a6a,
                ink_tertiary: 0x6a6a6a,
                raised: 0xffffff,
                wash: 0xf2f2f2,
                hover: 0xebebeb,
                pressed: 0xdddddd,
                hairline: 0xebebeb,
                control_line: 0xdddddd,
                accent,
                accent_fill,
                mint: 0x1f7a4c,
                amber: 0x9a5b00,
                track: 0xf2f2f2,
                thumb: 0xffffff,
                dark: false,
            }
        }
    }
}

/// `color` at `alpha` of 255.
pub(crate) fn faded(color: u32, alpha: u8) -> gpui::Rgba {
    rgba((color << 8) | u32::from(alpha))
}

/// The system's font with digits of one width, so that counts do not shift as they grow.
pub(crate) fn digits(weight: FontWeight) -> Font {
    tabular(".SystemUIFont", weight)
}

/// The same, rounded, for a large count.
pub(crate) fn rounded_digits(weight: FontWeight) -> Font {
    let family = if cfg!(target_os = "macos") {
        ".AppleSystemUIFontRounded"
    } else {
        ".SystemUIFont"
    };
    tabular(family, weight)
}

fn tabular(family: &'static str, weight: FontWeight) -> Font {
    Font {
        family: family.into(),
        features: FontFeatures(Arc::new(vec![("tnum".into(), 1)])),
        weight,
        style: FontStyle::Normal,
        fallbacks: None,
    }
}

/// A card's heading: its mark in the accent beside its name.
pub(crate) fn heading(glyph: &'static str, title: &'static str, tones: Tones) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(icon(glyph, 15., tones.accent).flex_none())
        .child(
            div()
                .text_size(px(15.))
                .line_height(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(tones.ink))
                .child(title),
        )
}

pub(crate) fn divider(tones: Tones) -> Div {
    div().flex_none().w_full().h(px(1.)).bg(rgb(tones.hairline))
}

/// The switch: 40 by 24, blue when on, the control line's grey when off, a white knob.
/// The caller says what a press does, and only while it is enabled.
pub(crate) fn switch(
    id: impl Into<ElementId>,
    on: bool,
    enabled: bool,
    tones: Tones,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .w(px(40.))
        .h(px(24.))
        .p(px(2.))
        .flex()
        .items_center()
        .when(on, |track| track.justify_end())
        .rounded_full()
        .bg(rgb(if on {
            tones.accent_fill
        } else {
            tones.control_line
        }))
        .child(
            div()
                .size(px(20.))
                .rounded_full()
                .bg(rgb(0xffffff))
                .shadow(vec![chrome::shadow(1., 2., 0x0000_0033)]),
        )
        .when(enabled, |track| track.cursor_pointer())
        .when(!enabled, |track| track.opacity(0.45))
}

/// The button: white with the control line, or blue on its own shadow for the one button to
/// press (`primary`). The caller says what a press does, and only while it is enabled.
pub(crate) fn pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    enabled: bool,
    tones: Tones,
) -> Stateful<Div> {
    let base = div()
        .id(id)
        .flex_none()
        .h(px(32.))
        .px(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::button(32.))
        .whitespace_nowrap()
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD);
    let base = match (primary, enabled) {
        (true, true) => base
            .bg(rgb(tones.accent_fill))
            .text_color(rgb(0xffffff))
            .shadow(vec![
                chrome::shadow(1., 2., if tones.dark { 0x0000_0066 } else { 0x0000_001a }),
                BoxShadow {
                    color: faded(tones.accent_fill, if tones.dark { 0x59 } else { 0x4d }).into(),
                    offset: point(px(0.), px(3.)),
                    blur_radius: px(8.),
                    spread_radius: px(0.),
                },
            ]),
        (true, false) => base
            .bg(rgb(tones.hover))
            .text_color(rgb(tones.ink_tertiary)),
        (false, _) => base
            .border_1()
            .border_color(rgb(tones.control_line))
            .bg(rgb(tones.raised))
            .text_color(rgb(tones.ink)),
    };
    base.when(enabled, |pill| {
        pill.cursor_pointer().hover(move |style| {
            if primary {
                style.opacity(0.92)
            } else {
                style
                    .bg(rgb(tones.wash))
                    .border_color(faded(tones.ink_tertiary, 0x99))
            }
        })
    })
    .when(!primary && !enabled, |pill| pill.opacity(0.45))
    .child(label.into())
}

/// The Mac's own small button, as a note offers one.
pub(crate) fn mac_button(
    id: impl Into<ElementId>,
    label: &'static str,
    tones: Tones,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(22.))
        .px(px(10.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .border_1()
        .border_color(rgba(if tones.dark { 0xffff_ff14 } else { 0x0000_001a }))
        .bg(rgb(if tones.dark { 0x5a5a5f } else { 0xffffff }))
        .shadow(vec![chrome::shadow(0.5, 1.5, 0x0000_001f)])
        .text_size(px(13.))
        .line_height(px(16.))
        .text_color(rgb(tones.ink))
        .cursor_pointer()
        .active(|style| style.opacity(0.75))
        .child(label)
}

/// A full-width row to press: a mark and its words, filled under the pointer.
pub(crate) fn row_button(
    id: impl Into<ElementId>,
    glyph: &'static str,
    label: &'static str,
    tones: Tones,
) -> Stateful<Div> {
    div()
        .id(id)
        .w_full()
        .min_h(px(30.))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded(px(12.))
        .text_size(px(13.))
        .line_height(px(16.))
        .text_color(rgb(tones.ink))
        .cursor_pointer()
        .hover(move |style| style.bg(rgb(tones.hover)))
        .active(move |style| style.bg(rgb(tones.pressed)))
        .child(icon(glyph, 14., tones.ink).flex_none())
        .child(label)
}

/// A white field 36 high with the control line, blue with its halo while it has the
/// keyboard. The caller puts the input in it.
pub(crate) fn field(focused: bool, tones: Tones) -> Div {
    div()
        .min_h(px(36.))
        .min_w_0()
        .px(px(12.))
        .flex()
        .items_center()
        .overflow_hidden()
        .rounded(px(12.))
        .bg(rgb(tones.raised))
        .text_size(px(13.5))
        .line_height(px(17.))
        .text_color(rgb(tones.ink))
        .map(|field| {
            if focused {
                field
                    .border(px(1.5))
                    .border_color(rgb(tones.accent))
                    .shadow(vec![BoxShadow {
                        color: faded(tones.accent, 0x2e).into(),
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(0.),
                        spread_radius: px(3.),
                    }])
            } else {
                field.border_1().border_color(rgb(tones.control_line))
            }
        })
}

/// The track of a choice among a few; its parts come from [`segment`].
pub(crate) fn segments(tones: Tones) -> Div {
    div()
        .flex()
        .flex_none()
        .gap(px(2.))
        .p(px(3.))
        .rounded(radius::FIELD)
        .bg(rgb(tones.track))
}

/// One of a few: the one in force a white tile lifted off the track.
pub(crate) fn segment(
    id: impl Into<ElementId>,
    title: &'static str,
    on: bool,
    palette: Palette,
) -> Stateful<Div> {
    let tones = Tones::of(palette);
    div()
        .id(id)
        .h(px(30.))
        .px(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::FIELD - px(3.))
        .whitespace_nowrap()
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(if on {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(rgb(if on { tones.ink } else { tones.ink_secondary }))
        .when(on, |segment| {
            segment.bg(rgb(tones.thumb)).shadow(palette.tab_lift())
        })
        .cursor_pointer()
        .child(title)
}
