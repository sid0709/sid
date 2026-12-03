use gpui::{BoxShadow, Hsla, Rgba, point, px};

pub(crate) fn hex_rgb(hex: u32) -> Rgba {
    Rgba {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a: 1.0,
    }
}

pub(crate) fn rgba_f(r: u8, g: u8, b: u8, a: f32) -> Rgba {
    Rgba {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a: a.clamp(0.0, 1.0),
    }
}

pub(crate) fn rgba_hsla(r: u8, g: u8, b: u8, a: f32) -> Hsla {
    rgba_f(r, g, b, a).into()
}

pub(crate) fn hex_rgba(hex: u32, a: f32) -> Rgba {
    let mut c = hex_rgb(hex);
    c.a = a.clamp(0.0, 1.0);
    c
}

#[derive(Clone, Copy)]
pub(crate) struct SfTheme {
    pub dark: bool,
    pub bg: Rgba,
    pub bg2: Rgba,
    pub ink: Rgba,
    pub ink2: Rgba,
    pub ink3: Rgba,
    pub glass: Rgba,
    pub glass2: Rgba,
    pub brd: Rgba,
    pub hair: Rgba,
    pub acc: Rgba,
    pub acc2: Rgba,
    pub accs: Rgba,
    pub accm: Rgba,
    pub ok: Rgba,
    pub ok_soft: Rgba,
    pub ok_brd: Rgba,
    pub neu: (u8, u8, u8),
    pub acc_rgb: (u8, u8, u8),
}

impl SfTheme {
    pub(crate) fn get(dark: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg: hex_rgb(0x06080E),
                bg2: hex_rgb(0x0B0E17),
                ink: hex_rgb(0xEDF0FA),
                ink2: hex_rgb(0xA3A9BD),
                ink3: hex_rgb(0x626A80),
                glass: rgba_f(20, 24, 38, 0.72),
                glass2: rgba_f(28, 33, 50, 0.88),
                brd: rgba_f(255, 255, 255, 0.09),
                hair: rgba_f(255, 255, 255, 0.08),
                acc: hex_rgb(0x7C8BFF),
                acc2: hex_rgb(0xA9B3FF),
                accs: rgba_f(124, 139, 255, 0.14),
                accm: rgba_f(124, 139, 255, 0.26),
                ok: hex_rgb(0x17A673),
                ok_soft: rgba_f(23, 166, 115, 0.10),
                ok_brd: rgba_f(23, 166, 115, 0.28),
                neu: (170, 182, 255),
                acc_rgb: (124, 139, 255),
            }
        } else {
            Self {
                dark: false,
                bg: hex_rgb(0xF4F6FA),
                bg2: hex_rgb(0xEEF1F7),
                ink: hex_rgb(0x0D1222),
                ink2: hex_rgb(0x545B70),
                ink3: hex_rgb(0x9399AA),
                glass: rgba_f(255, 255, 255, 0.70),
                glass2: rgba_f(255, 255, 255, 0.88),
                brd: rgba_f(255, 255, 255, 0.96),
                hair: rgba_f(13, 18, 34, 0.075),
                acc: hex_rgb(0x4A63FF),
                acc2: hex_rgb(0x7F8FFF),
                accs: rgba_f(74, 99, 255, 0.095),
                accm: rgba_f(74, 99, 255, 0.19),
                ok: hex_rgb(0x17A673),
                ok_soft: rgba_f(23, 166, 115, 0.075),
                ok_brd: rgba_f(23, 166, 115, 0.22),
                neu: (30, 40, 90),
                acc_rgb: (74, 99, 255),
            }
        }
    }

    pub(crate) fn neu_alpha(&self, a: f32) -> Rgba {
        rgba_f(self.neu.0, self.neu.1, self.neu.2, a)
    }

    pub(crate) fn acc_alpha(&self, a: f32) -> Rgba {
        rgba_f(self.acc_rgb.0, self.acc_rgb.1, self.acc_rgb.2, a)
    }

    pub(crate) fn panel_shadow(&self) -> Vec<BoxShadow> {
        if self.dark {
            vec![BoxShadow {
                color: rgba_hsla(0, 0, 0, 0.62),
                offset: point(px(0.), px(14.)),
                blur_radius: px(38.),
                spread_radius: px(-12.),
            }]
        } else {
            vec![
                BoxShadow {
                    color: rgba_hsla(13, 18, 34, 0.035),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(2.),
                    spread_radius: px(0.),
                },
                BoxShadow {
                    color: rgba_hsla(30, 40, 90, 0.13),
                    offset: point(px(0.), px(10.)),
                    blur_radius: px(28.),
                    spread_radius: px(-10.),
                },
            ]
        }
    }

    pub(crate) fn cmd_shadow(&self, focused: bool) -> Vec<BoxShadow> {
        let mut out = self.panel_shadow();
        if focused {
            out.push(BoxShadow {
                color: self.accs.into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(5.),
            });
        }
        out
    }

    pub(crate) fn lane_shadow(&self, flash: bool) -> Vec<BoxShadow> {
        if flash {
            vec![
                BoxShadow {
                    color: self.acc.into(),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(2.),
                },
                BoxShadow {
                    color: self.acc_alpha(0.35).into(),
                    offset: point(px(0.), px(10.)),
                    blur_radius: px(28.),
                    spread_radius: px(-8.),
                },
            ]
        } else {
            vec![BoxShadow {
                color: if self.dark {
                    rgba_hsla(0, 0, 0, 0.45)
                } else {
                    rgba_hsla(20, 30, 80, 0.12)
                },
                offset: point(px(0.), px(4.)),
                blur_radius: px(16.),
                spread_radius: px(-8.),
            }]
        }
    }

    pub(crate) fn tip_shadow(&self) -> Vec<BoxShadow> {
        vec![BoxShadow {
            color: if self.dark {
                rgba_hsla(0, 0, 0, 0.72)
            } else {
                rgba_hsla(20, 30, 80, 0.28)
            },
            offset: point(px(0.), px(18.)),
            blur_radius: px(46.),
            spread_radius: px(-14.),
        }]
    }

    pub(crate) fn acc_glow_shadow(&self, y: f32, blur: f32, alpha: f32) -> BoxShadow {
        BoxShadow {
            color: self.acc_alpha(alpha).into(),
            offset: point(px(0.), px(y)),
            blur_radius: px(blur),
            spread_radius: px(-4.),
        }
    }
}
