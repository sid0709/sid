use gpui::{BoxShadow, Div, FontWeight, Styled, div, point, px, rgb, rgba};

/// The colors of the browser's chrome in one theme, as plain `0xRRGGBB` numbers. They are the
/// values of `design_tokens` (Astryx: cream and ink), blended where the tokens are translucent,
/// on the plane each is drawn on.
#[derive(Clone, Copy)]
pub(crate) struct Palette {
    /// A card, a menu, a field: what is raised over the chrome.
    pub surface: u32,
    pub plate: u32,
    /// The window's frame: the color of the strip of tabs and of the sidebar, which a space (or
    /// a tint, or a private window) gives it.
    pub canvas: u32,
    /// The plane under the toolbar, the bars and the page: the frame mixed toward white.
    pub surf: u32,
    /// What the pointer is over, and a chip.
    pub wash: u32,
    /// A hairline between parts.
    pub line: u32,
    /// The edge of a control.
    pub outline: u32,
    pub ink: u32,
    /// The ink of what is secondary, and of icons.
    pub muted: u32,
    /// The ink of what cannot be pressed, and of a placeholder.
    pub subtle: u32,
    /// The ink of the icons of buttons, and of what is pressed but not yet.
    pub icon: u32,
    /// The ink of an icon that cannot be pressed now.
    pub disabled: u32,
    /// What waits: text and marks that say so.
    pub amber: u32,
    pub dark: bool,
    pub accent: Option<u32>,
}

/// The link color of the canvas, which is Sid's accent unless the profile chose another.
pub(crate) const ACCENT: u32 = 0x0064e0;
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
    canvas: 0xeceae5,
    surf: 0xf8f7f5,
    wash: 0xf1f1f0,
    line: 0xebeff2,
    outline: 0xdce3e8,
    ink: 0x15110c,
    muted: 0x445564,
    subtle: 0x6a7785,
    icon: 0x4e606f,
    disabled: 0xa4b0bc,
    amber: 0x753f07,
    dark: false,
    accent: None,
};
pub(crate) const DARK: Palette = Palette {
    surface: 0x272420,
    plate: 0x2d2a25,
    canvas: 0x1c1b19,
    surf: 0x2d2c2a,
    wash: 0x393631,
    line: 0x383634,
    outline: 0x454442,
    ink: 0xf2ede6,
    muted: 0xb6bfc8,
    subtle: 0x8e99a5,
    icon: 0xa6b1bc,
    disabled: 0x6a7480,
    amber: 0xf3ca7c,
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
        self.subtle
    }

    /// Sid's blue as text and marks, which is lighter on dark planes.
    pub fn accent_ink(self) -> u32 {
        if self.dark { 0x7fb2ff } else { ACCENT }
    }

    /// What is safe, such as asking first.
    pub fn mint(self) -> u32 {
        if self.dark { 0x63d182 } else { 0x0d8626 }
    }

    /// The line round a control, which in dark has to show on a raised plane.
    pub fn control_line(self) -> u32 {
        self.outline
    }

    pub fn hover(self) -> u32 {
        self.wash
    }

    pub fn pressed(self) -> u32 {
        if self.dark { 0x3f3c38 } else { 0xe8e7e7 }
    }

    pub fn hairline(self) -> u32 {
        self.line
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
            .rounded(design_tokens::radius::CARD)
    }
}
