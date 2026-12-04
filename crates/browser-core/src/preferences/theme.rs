use serde::{Deserialize, Serialize};

pub type TintColor = (u16, u16);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeTint {
    colors: Vec<TintColor>,
}

impl ThemeTint {
    pub const DEFAULT_COLOR: TintColor = (620, 300);

    pub fn new(colors: Vec<TintColor>) -> Option<Self> {
        if (1..=3).contains(&colors.len())
            && colors
                .iter()
                .all(|&(hue, saturation)| hue <= 1000 && saturation <= 1000)
        {
            Some(Self { colors })
        } else {
            None
        }
    }

    pub fn colors(&self) -> &[TintColor] {
        &self.colors
    }
}

impl ThemeTint {
    pub fn canvas_color(&self, base: u32, light: bool) -> u32 {
        if self.colors.is_empty() {
            return base;
        }
        let (lightness, strength) = if light { (0.5, 0.06) } else { (0.55, 0.08) };
        let mut totals = [0.; 3];
        for &(hue, saturation) in &self.colors {
            let rgb = hsl(hue, saturation, lightness);
            for (channel, total) in totals.iter_mut().enumerate() {
                *total += rgb[channel];
            }
        }
        totals
            .iter()
            .zip([16, 8, 0])
            .fold(0, |color, (total, shift)| {
                let average = total / self.colors.len() as f64;
                let original = f64::from((base >> shift) & 255);
                let mixed = original * (1. - strength) + average * 255. * strength;
                color | ((mixed.round() as u32) << shift)
            })
    }
}

fn hsl(hue: u16, saturation: u16, lightness: f64) -> [f64; 3] {
    let hue = f64::from(hue % 1000) * 0.006;
    let saturation = f64::from(saturation.clamp(300, 900)) * 0.001;
    let chroma = (1. - (2. * lightness - 1.).abs()) * saturation;
    let intermediate = chroma * (1. - (hue % 2. - 1.).abs());
    let rgb = match hue as u8 {
        0 => [chroma, intermediate, 0.],
        1 => [intermediate, chroma, 0.],
        2 => [0., chroma, intermediate],
        3 => [0., intermediate, chroma],
        4 => [intermediate, 0., chroma],
        _ => [chroma, 0., intermediate],
    };
    rgb.map(|value| value + lightness - chroma / 2.)
}
