use gpui::{BoxShadow, Div, Styled, div, point, px, rgb, rgba};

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

impl Palette {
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
