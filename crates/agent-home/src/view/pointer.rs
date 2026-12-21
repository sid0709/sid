//! Sid's cursor over the page, as the canvas draws it: where the run last moved the cursor the person sees it by on
//! its tab (the page script's `cursor`), drawn over the tab's picture where the page shows it, with Sid's name. It
//! glides to each new place as the canvas eases it, rings where it pressed and, while its mission works, rings softly
//! now and then, so that the person sees Sid at work. The view is drawn for those moments only (`home/motion.rs`).

use std::{
    cell::RefCell,
    sync::Arc,
    time::{Duration, Instant},
};

use design_tokens::{SID_BLUE, text};
use gpui::{
    AnyElement, App, BorderStyle, Bounds, ContentMask, Corners, Edges, FontWeight, Hsla, Pixels,
    Point, RenderImage, TextRun, Window, canvas, div, point, prelude::*, px, quad, rgb, size,
    transparent_black, white,
};
use sid_harness::mission::board::Standing;

use crate::{AgentHome, home::Shown, named::Named as _};

/// Where the run moved the cursor on its tab, in the page's CSS pixels, whether it pressed there, and which move that
/// was, as the window counts them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pointer {
    pub x: f32,
    pub y: f32,
    pub click: bool,
    pub moved: u64,
}

/// How long the cursor glides to a new place: the canvas's 0.7 s.
const GLIDE: Duration = Duration::from_millis(700);
/// How long the ring of a press shows.
const PRESS: Duration = Duration::from_millis(450);
/// How often the cursor rings softly while its mission works, and how long a ring shows.
pub(crate) const PULSE_EVERY: Duration = Duration::from_millis(2800);
const PULSE: Duration = Duration::from_millis(700);
/// The colour of the ring of the page script's cursor (`see/page.js`).
const RING: u32 = 0x9F94F7;
/// Sid's cursor, a dark rounded arrow in a purple-to-blue glow (the page script draws the same, `see/page.js`): 40
/// points square with its tip at (9, 9), drawn a little smaller over the page.
const CURSOR_SVG: &[u8] = include_bytes!("../../assets/agent-cursor.svg");
const CURSOR_SIZE: f32 = 40.;
const CURSOR_TIP: f32 = 9.;
const CURSOR_SCALE: f32 = 0.85;
/// How much of the cursor shows while the person drives the tab.
const CURSOR_DIM: f32 = 0.35;

thread_local! {
    /// The cursor's picture, as it shows and dimmed, rasterized once.
    static CURSOR: RefCell<Option<[Arc<RenderImage>; 2]>> = const { RefCell::new(None) };
}

/// The cursor as it is drawn: the mission it is of, the move it shows, where it glides from and to (fractions of the
/// page) and since when, and when the ring of its last press begins.
#[derive(Clone, Copy, Default)]
pub(crate) struct Glide {
    mission: Option<u64>,
    moved: u64,
    from: (f32, f32),
    to: (f32, f32),
    since: Option<Instant>,
    pressed: Option<Instant>,
}

impl Glide {
    /// Takes the cursor of the mission shown, on a page `css` pixels large: a new place begins a glide from where the
    /// cursor is drawn now, and a press rings once the cursor is there. Another mission's cursor stands at once.
    pub(crate) fn follow(&mut self, mission: u64, pointer: Pointer, css: (f32, f32), now: Instant) {
        let to = (
            (pointer.x / css.0.max(1.)).clamp(0., 1.),
            (pointer.y / css.1.max(1.)).clamp(0., 1.),
        );
        if self.mission != Some(mission) {
            *self = Self {
                mission: Some(mission),
                moved: pointer.moved,
                from: to,
                to,
                since: None,
                pressed: None,
            };
            return;
        }
        if pointer.moved == self.moved {
            return;
        }
        self.moved = pointer.moved;
        if to != self.to {
            self.from = self.at(now);
            self.to = to;
            self.since = Some(now);
        }
        if pointer.click {
            let there = self.since.map_or(now, |since| (since + GLIDE).max(now));
            self.pressed = Some(there);
        }
    }

    /// Whether this is the cursor of `mission`.
    pub(crate) fn of(&self, mission: u64) -> bool {
        self.mission == Some(mission)
    }

    /// Where the cursor is drawn at `now`, as fractions of the page: on its way, eased as the canvas eases it.
    pub(crate) fn at(&self, now: Instant) -> (f32, f32) {
        let Some(since) = self.since else {
            return self.to;
        };
        let done = now.saturating_duration_since(since).as_secs_f32() / GLIDE.as_secs_f32();
        let k = ease(done.min(1.));
        (
            self.from.0 + (self.to.0 - self.from.0) * k,
            self.from.1 + (self.to.1 - self.from.1) * k,
        )
    }

    /// How far the ring of the last press is, 0 to 1, while it shows.
    fn press(&self, now: Instant) -> Option<f32> {
        let begins = self.pressed?;
        let done = now.checked_duration_since(begins)?.as_secs_f32() / PRESS.as_secs_f32();
        (done < 1.).then_some(done)
    }

    /// Whether the cursor moves at `now`: on its way, or its press still to ring or ringing.
    pub(crate) fn moving(&self, now: Instant) -> bool {
        self.since.is_some_and(|since| now < since + GLIDE)
            || self.pressed.is_some_and(|begins| now < begins + PRESS)
    }
}

/// How far a soft ring is, 0 to 1, while one shows: one every `PULSE_EVERY` from `epoch`.
pub(crate) fn pulse(epoch: Instant, now: Instant) -> Option<f32> {
    let phase = now.saturating_duration_since(epoch).as_millis() % PULSE_EVERY.as_millis();
    let done = phase as f32 / PULSE.as_millis() as f32;
    (done < 1.).then_some(done)
}

/// The canvas's easing, `cubic-bezier(0.2, 0.8, 0.2, 1)`: how far along the way at `t` of the time.
fn ease(t: f32) -> f32 {
    let curve = |s: f32, a: f32, b: f32| {
        3. * (1. - s) * (1. - s) * s * a + 3. * (1. - s) * s * s * b + s * s * s
    };
    // The curve's parameter whose time is `t`, found by halving: the time only grows along this curve.
    let (mut low, mut high) = (0., 1.);
    for _ in 0..24 {
        let middle = (low + high) / 2.;
        if curve(middle, 0.2, 0.2) < t {
            low = middle;
        } else {
            high = middle;
        }
    }
    curve((low + high) / 2., 0.8, 1.)
}

/// The cursor of `mission` over its page, while the mission is live and its run has moved the cursor on a page it
/// pictured: dim and waiting while the person drives the tab.
pub(super) fn cursor(home: &AgentHome, mission: &Shown) -> Option<AnyElement> {
    let picture = mission.page.as_ref().or(mission.preview.as_ref())?;
    let (pointer, css) = (mission.pointer?, mission.page_css?);
    let standing = mission.card.standing;
    if !matches!(
        standing,
        Standing::Working | Standing::NeedsYou | Standing::Taken
    ) {
        return None;
    }
    let shape = picture.size(0);
    let image = (shape.width.0 as f32, shape.height.0 as f32);
    let mut glide = home.glide;
    if !glide.of(mission.key) {
        glide.follow(mission.key, pointer, css, Instant::now());
    }
    let (epoch, taken) = (home.cursor_epoch(), standing == Standing::Taken);
    let pulsing = standing == Standing::Working;
    let key = mission.key;
    Some(
        div()
            .id(("fa-cursor", key))
            .named(|| "fa-cursor".into())
            .absolute()
            .inset_0()
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        paint(bounds, image, glide, (epoch, pulsing, taken), window, cx)
                    },
                )
                .size_full(),
            )
            .into_any_element(),
    )
}

/// Draws the cursor at its place on the picture, as `ObjectFit::Contain` lays the picture in `bounds`.
fn paint(
    bounds: Bounds<Pixels>,
    image: (f32, f32),
    glide: Glide,
    (epoch, pulsing, taken): (Instant, bool, bool),
    window: &mut Window,
    cx: &mut App,
) {
    if image.0 <= 0. || image.1 <= 0. {
        return;
    }
    let now = Instant::now();
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let scale = (width / image.0).min(height / image.1);
    let (shown_width, shown_height) = (image.0 * scale, image.1 * scale);
    let left = f32::from(bounds.left()) + (width - shown_width) / 2.;
    let top = f32::from(bounds.top()) + (height - shown_height) / 2.;
    let (x, y) = glide.at(now);
    let tip = point(px(left + x * shown_width), px(top + y * shown_height));
    let alpha = if taken { 0.35 } else { 1. };
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        if pulsing && let Some(done) = pulse(epoch, now) {
            ring(window, tip, 9. + 16. * done, 0.45 * (1. - done));
        }
        if let Some(done) = glide.press(now) {
            ring(window, tip, 10. + 6. * done, 0.95 * (1. - done));
        }
        arrow(window, cx, tip, taken);
        label(
            window,
            cx,
            tip,
            if taken { "Sid waits" } else { "Sid" },
            alpha,
        );
    });
}

/// A ring round the cursor's tip, as the page script's ring of a press.
fn ring(window: &mut Window, center: Point<Pixels>, radius: f32, opacity: f32) {
    let r = px(radius);
    window.paint_quad(quad(
        Bounds::new(point(center.x - r, center.y - r), size(r * 2., r * 2.)),
        Corners::all(r),
        transparent_black(),
        Edges::all(px(2.)),
        Hsla::from(rgb(RING)).opacity(opacity),
        BorderStyle::Solid,
    ));
}

/// The cursor's picture with its tip at `tip`, dimmed while the person drives the tab.
fn arrow(window: &mut Window, cx: &App, tip: Point<Pixels>, taken: bool) {
    let Some(pictures) = CURSOR.with_borrow_mut(|cursor| {
        if cursor.is_none() {
            *cursor = picture(cx, 1.)
                .zip(picture(cx, CURSOR_DIM))
                .map(|(lit, dim)| [lit, dim]);
        }
        cursor.clone()
    }) else {
        return;
    };
    let side = px(CURSOR_SIZE * CURSOR_SCALE);
    let corner = point(
        tip.x - px(CURSOR_TIP * CURSOR_SCALE),
        tip.y - px(CURSOR_TIP * CURSOR_SCALE),
    );
    let picture = pictures[usize::from(taken)].clone();
    window
        .paint_image(
            Bounds::new(corner, size(side, side)),
            Corners::default(),
            picture,
            0,
            false,
        )
        .ok();
}

/// The cursor's SVG rasterized in colour at `alpha`, as GPUI keeps pictures: BGRA, not premultiplied. GPUI's own
/// rasterizing leaves the SVG's pixels in RGBA order and premultiplied, which is put right here.
fn picture(cx: &App, alpha: f32) -> Option<Arc<RenderImage>> {
    let raster = gpui::Image::from_bytes(gpui::ImageFormat::Svg, CURSOR_SVG.to_vec())
        .to_image_data(cx.svg_renderer())
        .ok()?;
    let shape = raster.size(0);
    let pixels = raster
        .as_bytes(0)?
        .chunks_exact(4)
        .flat_map(|pixel| {
            let [red, green, blue, a] = [pixel[0], pixel[1], pixel[2], pixel[3]];
            let straight = |channel: u8| {
                if a == 0 {
                    0
                } else {
                    (u16::from(channel) * 255 / u16::from(a)).min(255) as u8
                }
            };
            let a = (f32::from(a) * alpha).round() as u8;
            [straight(blue), straight(green), straight(red), a]
        })
        .collect();
    let buffer = image::RgbaImage::from_raw(shape.width.0 as u32, shape.height.0 as u32, pixels)?;
    Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
}

/// Sid's name in a pill at the arrow's foot, as the canvas has it.
fn label(window: &mut Window, cx: &mut App, tip: Point<Pixels>, words: &'static str, alpha: f32) {
    let mut font = gpui::font(text::FAMILY);
    font.weight = FontWeight::SEMIBOLD;
    let run = TextRun {
        len: words.len(),
        font,
        color: white().opacity(alpha),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let line = window
        .text_system()
        .shape_line(words.into(), px(12.), &[run], None);
    let pill = Bounds::new(
        point(tip.x + px(16.), tip.y + px(15.)),
        size(line.width + px(14.), px(18.)),
    );
    window.paint_quad(quad(
        pill,
        Corners {
            top_left: px(3.),
            top_right: px(9.),
            bottom_right: px(9.),
            bottom_left: px(9.),
        },
        Hsla::from(SID_BLUE).opacity(alpha),
        Edges::default(),
        transparent_black(),
        BorderStyle::Solid,
    ));
    line.paint(
        point(pill.left() + px(7.), pill.top() + px(1.)),
        px(16.),
        window,
        cx,
    )
    .ok();
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{GLIDE, Glide, PRESS, PULSE, PULSE_EVERY, Pointer, ease, pulse};

    fn moved(x: f32, y: f32, click: bool, moved: u64) -> Pointer {
        Pointer { x, y, click, moved }
    }

    #[test]
    fn the_easing_runs_from_start_to_end_and_is_ahead_halfway() {
        assert!(ease(0.).abs() < 1e-3 && (ease(1.) - 1.).abs() < 1e-3);
        // The canvas's curve is fast at first: well past the middle at half the time.
        assert!(ease(0.5) > 0.8);
        assert!((0..=10).map(|step| ease(step as f32 / 10.)).is_sorted());
    }

    #[test]
    fn a_new_place_glides_and_a_press_rings_once_the_cursor_is_there() {
        let page = (1000., 500.);
        let now = Instant::now();
        let mut glide = Glide::default();
        // A mission's first cursor stands where it is.
        glide.follow(1, moved(100., 100., false, 1), page, now);
        assert_eq!(glide.at(now), (0.1, 0.2));
        assert!(!glide.moving(now));
        // The same move again changes nothing; a new one glides there.
        glide.follow(1, moved(100., 100., false, 1), page, now);
        assert!(!glide.moving(now));
        glide.follow(1, moved(500., 250., false, 2), page, now);
        assert!(glide.moving(now));
        let (x, _) = glide.at(now + GLIDE / 2);
        assert!(x > 0.1 && x < 0.5, "{x}");
        assert_eq!(glide.at(now + GLIDE), (0.5, 0.5));
        assert!(!glide.moving(now + GLIDE));
        // A press at the same place, while the cursor is on its way, rings when it is there.
        glide.follow(1, moved(500., 250., true, 3), page, now + GLIDE / 2);
        assert!(glide.press(now + GLIDE / 2).is_none());
        assert!(glide.press(now + GLIDE + PRESS / 2).is_some());
        assert!(!glide.moving(now + GLIDE + PRESS));
        // Another mission's cursor stands at once where it is.
        glide.follow(2, moved(0., 0., false, 4), page, now);
        assert!(glide.of(2) && !glide.moving(now) && glide.at(now) == (0., 0.));
    }

    #[test]
    fn a_soft_ring_shows_a_while_in_each_round() {
        let epoch = Instant::now();
        assert!(pulse(epoch, epoch).is_some());
        assert!(pulse(epoch, epoch + PULSE + Duration::from_millis(10)).is_none());
        assert!(pulse(epoch, epoch + PULSE_EVERY).is_some());
    }
}
