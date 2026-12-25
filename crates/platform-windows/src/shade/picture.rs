//! The shadows of cards as one picture, on the pixels they fall on and clear on the others.

use super::Shadow;
use crate::region::{Edges, Rounded};

/// How many deviations from its middle a Gaussian is followed.
const REACH: f32 = 3.;

/// The cards of a window that cast shadows, and where those are drawn.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Scene {
    /// The card behind comes first.
    pub(super) casts: Vec<Cast>,
    /// The cards' own pixels, which no shadow is drawn on.
    pub(super) cards: Vec<Edges>,
    /// How wide and how tall the window is.
    pub(super) room: (i32, i32),
}

/// A card that casts shadows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Cast {
    pub(super) card: Rounded,
    pub(super) shadows: Vec<Shadow>,
    /// The pixels the shadows are drawn on: those in one of these rectangles, or all where there
    /// are none.
    pub(super) on: Option<Vec<Edges>>,
}

/// A picture with its top left at `left`, `top`.
#[cfg_attr(not(windows), allow(dead_code))]
pub(super) struct Picture {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) width: i32,
    pub(super) height: i32,
    /// Blue, green, red and alpha of each pixel, row by row; the colours are multiplied by the alpha.
    pub(super) pixels: Vec<[u8; 4]>,
}

impl Scene {
    /// Its shadows. None where they fall on nothing.
    pub(super) fn draw(&self) -> Option<Picture> {
        let room = [0, 0, self.room.0, self.room.1];
        let area = self
            .casts
            .iter()
            .filter_map(|cast| shared(cast.reach()?, room))
            .reduce(around)?;
        let [left, top, right, bottom] = area;
        let (width, height) = (right - left, bottom - top);
        let bell = Bell::new();
        let mut row = vec![[0_f32; 4]; width as usize];
        let mut seen = vec![false; width as usize];
        let mut pixels = Vec::with_capacity((width * height) as usize);
        for y in top..bottom {
            row.fill([0.; 4]);
            for cast in &self.casts {
                self.see(cast, y, left, &mut seen);
                for shadow in &cast.shadows {
                    let blur = Blur::of(cast.card, shadow);
                    let Some([from, _, to, _]) = shared(blur.reach(), [left, y, right, y + 1])
                    else {
                        continue;
                    };
                    let across = blur.row(y);
                    let span = (from - left) as usize..(to - left) as usize;
                    for ((x, under), _) in (from..to)
                        .zip(&mut row[span.clone()])
                        .zip(&seen[span])
                        .filter(|(_, seen)| **seen)
                    {
                        lay(under, shadow.color, across.at(x, &bell));
                    }
                }
            }
            pixels.extend(row.iter().map(|&[red, green, blue, alpha]| {
                [blue, green, red, alpha].map(|value| (value * 255. + 0.5) as u8)
            }));
        }
        Some(Picture {
            left,
            top,
            width,
            height,
            pixels,
        })
    }

    /// Whether the shadows of `cast` are drawn on each pixel of the row `y`, from `left` on.
    fn see(&self, cast: &Cast, y: i32, left: i32, seen: &mut [bool]) {
        let row = [left, y, left + seen.len() as i32, y + 1];
        seen.fill(cast.on.is_none());
        let on = cast.on.iter().flatten().map(|rect| (rect, true));
        for (rect, value) in on.chain(self.cards.iter().map(|rect| (rect, false))) {
            if let Some([from, _, to, _]) = shared(*rect, row) {
                seen[(from - left) as usize..(to - left) as usize].fill(value);
            }
        }
    }
}

/// Lays `color` over `under`, whose colours are multiplied by its alpha, as far as it `covers`.
fn lay(under: &mut [f32; 4], [red, green, blue, alpha]: [f32; 4], covers: f32) {
    let alpha = alpha * covers;
    for (under, over) in under.iter_mut().zip([red, green, blue, 1.]) {
        *under = over * alpha + *under * (1. - alpha);
    }
}

/// What two rectangles share.
fn shared(one: Edges, other: Edges) -> Option<Edges> {
    let both = [
        one[0].max(other[0]),
        one[1].max(other[1]),
        one[2].min(other[2]),
        one[3].min(other[3]),
    ];
    (both[0] < both[2] && both[1] < both[3]).then_some(both)
}

/// The rectangle round two.
fn around(one: Edges, other: Edges) -> Edges {
    [
        one[0].min(other[0]),
        one[1].min(other[1]),
        one[2].max(other[2]),
        one[3].max(other[3]),
    ]
}

impl Cast {
    /// The rectangle round every pixel its shadows are drawn on.
    fn reach(&self) -> Option<Edges> {
        let reach = self
            .shadows
            .iter()
            .map(|shadow| Blur::of(self.card, shadow).reach())
            .reduce(around)?;
        match &self.on {
            Some(on) => shared(reach, on.iter().copied().reduce(around)?),
            None => Some(reach),
        }
    }
}

/// A round rectangle, blurred. It is worked out as GPUI's shader does it (`shadow_fragment` in its
/// `shaders.hlsl`), so that a shadow goes on over a page as it begins beside it.
struct Blur {
    middle: (f32, f32),
    half: (f32, f32),
    radius: f32,
    sigma: f32,
}

impl Blur {
    fn of(card: Rounded, shadow: &Shadow) -> Self {
        let [left, top, right, bottom] = card.edges.map(|edge| edge as f32);
        let half = (
            (right - left) / 2. + shadow.spread,
            (bottom - top) / 2. + shadow.spread,
        );
        Self {
            middle: ((left + right) / 2., (top + bottom) / 2. + shadow.down),
            half,
            radius: card.radius.min(half.0).min(half.1).max(0.),
            sigma: shadow.sigma.max(0.),
        }
    }

    fn reach(&self) -> Edges {
        let far = REACH * self.sigma;
        [
            (self.middle.0 - self.half.0 - far).floor() as i32,
            (self.middle.1 - self.half.1 - far).floor() as i32,
            (self.middle.0 + self.half.0 + far).ceil() as i32,
            (self.middle.1 + self.half.1 + far).ceil() as i32,
        ]
    }

    /// The row of pixels at `y`.
    fn row(&self, y: i32) -> Row {
        let y = y as f32 + 0.5 - self.middle.1;
        if self.sigma == 0. {
            return Row::Sharp {
                middle: self.middle.0,
                inner: self.half.0 - self.radius,
                past: y.abs() - self.half.1 + self.radius,
                radius: self.radius,
            };
        }
        let (low, high) = (y - self.half.1, y + self.half.1);
        let far = REACH * self.sigma;
        let (start, end) = ((-far).clamp(low, high), far.clamp(low, high));
        let step = (end - start) / 4.;
        Row::Soft {
            middle: self.middle.0,
            per_pixel: self.sigma.recip(),
            parts: [0.5, 1.5, 2.5, 3.5].map(|part| {
                let away = start + step * part;
                let into = (self.half.1 - self.radius - (y - away).abs()).min(0.);
                let curve = (self.radius * self.radius - into * into).max(0.).sqrt();
                (
                    gaussian(away, self.sigma) * step,
                    (self.half.0 - self.radius + curve) / self.sigma,
                )
            }),
        }
    }
}

/// A row of pixels in a round rectangle with its middle at `middle`.
enum Row {
    /// One without a blur, the thin line round a card. The rectangle is round by `radius` round one
    /// that reaches `inner` to each side, and the row is `past` that one's upper or lower edge.
    Sharp {
        middle: f32,
        inner: f32,
        past: f32,
        radius: f32,
    },
    /// A blurred one, in deviations. Four rows of the shape give it their share: how much, and how
    /// far each goes to either side.
    Soft {
        middle: f32,
        per_pixel: f32,
        parts: [(f32, f32); 4],
    },
}

impl Row {
    /// How much of the pixel at `x` is covered.
    fn at(&self, x: i32, bell: &Bell) -> f32 {
        let x = x as f32 + 0.5;
        match self {
            Self::Sharp {
                middle,
                inner,
                past,
                radius,
            } => {
                let beside = (x - middle).abs() - inner;
                let away = beside.max(0.).hypot(past.max(0.)) + beside.max(*past).min(0.);
                (0.5 - (away - radius)).clamp(0., 1.)
            }
            Self::Soft {
                middle,
                per_pixel,
                parts,
            } => {
                let x = (x - middle).abs() * per_pixel;
                parts
                    .iter()
                    .map(|(share, far)| share * (bell.before(far - x) - bell.before(-far - x)))
                    .sum()
            }
        }
    }
}

fn gaussian(x: f32, sigma: f32) -> f32 {
    (-(x * x) / (2. * sigma * sigma)).exp() / ((2. * std::f32::consts::PI).sqrt() * sigma)
}

/// How much of a Gaussian lies before a point, looked up: it is asked eight times a pixel.
struct Bell(Vec<f32>);

impl Bell {
    /// How many points a deviation has.
    const FINE: f32 = 256.;

    fn new() -> Self {
        let last = (2. * REACH * Self::FINE) as i32;
        let before = |point: i32| {
            let away = point as f32 / Self::FINE - REACH;
            0.5 + 0.5 * erf(away * std::f32::consts::FRAC_1_SQRT_2)
        };
        Self((0..=last).map(before).collect())
    }

    /// How much lies before `away`, in deviations from the middle: nothing before its reach, and
    /// all of it after.
    fn before(&self, away: f32) -> f32 {
        let point = (away + REACH) * Self::FINE + 0.5;
        if point < 1. {
            return 0.;
        }
        self.0.get(point as usize).copied().unwrap_or(1.)
    }
}

/// The error function, by the shader's approximation.
fn erf(x: f32) -> f32 {
    let away = x.abs();
    let sum = 1. + (0.278393 + (0.230389 + 0.078108 * (away * away)) * away) * away;
    let square = sum * sum;
    (1. - 1. / (square * square)).copysign(x)
}

#[cfg(test)]
mod tests;
