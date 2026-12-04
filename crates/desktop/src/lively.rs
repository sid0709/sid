use gpui::{BoxShadow, Div, FontWeight, Styled, div, point, px, rgb, rgba};

#[derive(Clone, Copy)]
pub(crate) struct Palette {
    pub surface: u32,
    pub plate: u32,
    pub canvas: u32,
    pub wash: u32,
    pub line: u32,
    pub outline: u32,
    pub ink: u32,
    pub muted: u32,
    pub subtle: u32,
    pub amber: u32,
    pub dark: bool,
    pub accent: Option<u32>,
}

pub(crate) const ACCENT: u32 = 0x3d6cf5;
/// The system font's Medium. On macOS it sits a little over 500, and GPUI's matching answers a
/// plain 500 with Regular.
pub(crate) const MEDIUM: FontWeight = if cfg!(target_os = "macos") {
    FontWeight(520.)
} else {
    FontWeight::MEDIUM
};
pub(crate) const LIGHT: Palette = Palette {
    surface: 0xffffff,
    plate: 0xffffff,
    canvas: 0xf7f7f7,
    wash: 0xf2f2f2,
    line: 0xebebeb,
    outline: 0xdddddd,
    ink: 0x222222,
    muted: 0x6a6a6a,
    subtle: 0x8a8a8a,
    amber: 0x9a5b00,
    dark: false,
    accent: None,
};
pub(crate) const DARK: Palette = Palette {
    surface: 0x2a2a2f,
    plate: 0x303035,
    canvas: 0x161618,
    wash: 0x3a3a40,
    line: 0x3a3a40,
    outline: 0x46464d,
    ink: 0xf4f4f5,
    muted: 0xa1a1aa,
    subtle: 0xa1a1aa,
    amber: 0xf2b866,
    dark: true,
    accent: None,
};

fn shadow(y: f32, radius: f32, alpha: u8) -> BoxShadow {
    BoxShadow {
        color: rgba(u32::from(alpha)).into(),
        offset: point(px(0.), px(y)),
        blur_radius: px(radius),
        spread_radius: px(0.),
    }
}

fn tinted(color: u32, strength: f32) -> gpui::Rgba {
    rgba((color << 8) | (strength.clamp(0., 1.) * 255.).round() as u32)
}

impl Palette {
    /// The quieter ink: what cannot be pressed, and a placeholder.
    pub fn tertiary(self) -> u32 {
        if self.dark { 0x909098 } else { 0x6a6a6a }
    }

    /// Sid's blue as text and marks, which is lighter on dark planes.
    pub fn accent_ink(self) -> u32 {
        if self.dark { 0x8faaff } else { ACCENT }
    }

    /// What is safe, such as asking first.
    pub fn mint(self) -> u32 {
        if self.dark { 0x86d1a4 } else { 0x1f7a4c }
    }

    /// The line round a control, which in dark has to show on a raised plane.
    pub fn control_line(self) -> u32 {
        if self.dark { 0x46464d } else { 0xdddddd }
    }

    pub fn hover(self) -> u32 {
        if self.dark { 0x26262b } else { 0xebebeb }
    }

    pub fn pressed(self) -> u32 {
        if self.dark { 0x303035 } else { 0xdddddd }
    }

    pub fn hairline(self) -> u32 {
        if self.dark { 0x2e2e33 } else { 0xebebeb }
    }

    /// Sid's blue as a wash over a plane.
    pub fn tint(self, strength: f32) -> gpui::Rgba {
        tinted(
            self.accent_ink(),
            if self.dark { strength * 1.4 } else { strength },
        )
    }

    pub fn faded(self, color: u32, strength: f32) -> gpui::Rgba {
        tinted(color, strength)
    }

    /// The composer's lift while the pointer or the keys are on it.
    pub fn raised_lift(self) -> Vec<BoxShadow> {
        vec![
            shadow(2., 4., if self.dark { 128 } else { 20 }),
            shadow(
                8.,
                if self.dark { 24. } else { 22. },
                if self.dark { 115 } else { 26 },
            ),
        ]
    }

    /// A filled button's own shadow, in its color.
    pub fn button_lift(self, color: u32, strength: f32) -> Vec<BoxShadow> {
        let strength = if self.dark { strength + 0.05 } else { strength };
        vec![
            shadow(1., 2., if self.dark { 102 } else { 26 }),
            BoxShadow {
                color: tinted(color, strength).into(),
                offset: point(px(0.), px(3.)),
                blur_radius: px(8.),
                spread_radius: px(0.),
            },
        ]
    }

    pub fn panel_lift(self) -> Vec<BoxShadow> {
        vec![
            shadow(1., 2., if self.dark { 128 } else { 10 }),
            shadow(6., 16., if self.dark { 102 } else { 31 }),
        ]
    }

    pub fn address_lift(self) -> Vec<BoxShadow> {
        vec![
            shadow(1., 2., if self.dark { 128 } else { 20 }),
            shadow(4., 12., if self.dark { 89 } else { 13 }),
        ]
    }

    pub fn tab_lift(self) -> Vec<BoxShadow> {
        vec![
            shadow(1., 2., if self.dark { 128 } else { 15 }),
            shadow(2., 8., if self.dark { 89 } else { 18 }),
        ]
    }

    pub fn card(self) -> Div {
        div()
            .bg(rgb(self.surface))
            .border_1()
            .border_color(rgb(self.line))
            .rounded(px(14.))
    }
}
