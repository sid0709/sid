//! What Full Agent paints by hand: the wash of its ground, and on the board the grid, the circuit's traces with what
//! flows along them, and the ring round Sid. Where things stand is `geometry`'s; this draws them at the board's scale.

mod strokes;

pub(crate) use strokes::Strokes;

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui::{
    App, Bounds, Corners, IntoElement, Path, PathBuilder, Pixels, Rgba, Styled,
    TransformationMatrix, Window, canvas, fill, point, px, size,
};

use crate::{
    assets::{ASSET_PREFIX, blobs},
    geometry::{self, BOARD, CORNER, RING, SID, SID_RADIUS},
    theme::SfTheme,
};

/// How far apart the dots of a flow are, and how long one takes to reach the next one's place.
const FLOW_GAP: f32 = 26.0;
const FLOW_MS: f64 = 1100.0;
/// The gap between the board's column and a panel beside it, which a trunk crosses.
pub(crate) const GAP: f32 = 20.0;

/// The ground's wash: three soft blobs that drift, still when nothing is to move.
pub(crate) fn ground(now_ms: f64, calm: bool, theme: SfTheme) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (w, h) = (
                bounds.size.width.to_f64() as f32,
                bounds.size.height.to_f64() as f32,
            );
            if w <= 1.0 || h <= 1.0 {
                return;
            }
            let (ox, oy) = (
                bounds.origin.x.to_f64() as f32,
                bounds.origin.y.to_f64() as f32,
            );
            let t = if calm { 0.0 } else { (now_ms * 0.001) as f32 };
            let strength = if theme.dark { 0.8 } else { 1.0 };
            let all = blobs();
            let blobs = [
                (
                    all.one.clone(),
                    0.46 * w,
                    0.27 * w,
                    0.02 * h,
                    26.0_f32,
                    0.0_f32,
                ),
                (all.two.clone(), 0.38 * w, 0.62 * w, 0.44 * h, 32.0, -9.0),
                (all.three.clone(), 0.34 * w, 0.02 * w, 0.50 * h, 38.0, -4.0),
            ];
            for (image, base, x, y, period, delay) in blobs {
                let k = 0.5 - 0.5 * (((t + delay) / period) * std::f32::consts::PI).cos();
                let diameter = base * (1.0 + 0.12 * k) * 1.25 * strength;
                let (cx, cy) = (
                    ox + x + base * 0.5 + 0.06 * w * k,
                    oy + y + base * 0.5 - 0.05 * h * k,
                );
                let rect = Bounds::new(
                    point(px(cx - diameter * 0.5), px(cy - diameter * 0.5)),
                    size(px(diameter), px(diameter)),
                );
                let _ = window.paint_image(rect, Corners::default(), image, 0, false);
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// A trace of the circuit.
#[derive(Clone)]
pub(crate) struct Trace {
    /// Its points in the board's units, from where its flow begins.
    pub points: Vec<(f32, f32)>,
    pub color: Rgba,
    pub width: f32,
    /// Something flows along it: forward, or back when `Some(true)`.
    pub flow: Option<bool>,
    /// It runs on past the board to the panel beside its last point (`Some(true)`) or its first.
    pub reach: Option<bool>,
}

/// What Sid's ring says.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ring {
    Idle,
    Working,
    NeedsYou,
    /// The person holds a tab.
    Waiting,
}

pub(crate) struct Board {
    pub traces: Vec<Trace>,
    pub ring: Ring,
    pub now_ms: f64,
    pub calm: bool,
    pub theme: SfTheme,
    /// The strokes built for the room, which the next frames paint again.
    pub strokes: Rc<RefCell<Strokes>>,
    /// How much bigger than at rest Sid is drawn, as he breathes.
    pub breath: f32,
}

/// The room the stage leaves for the board, which it records in `stage` for the backdrop (`board`) and for the
/// elements laid out over the board in the next frame.
pub(crate) fn place(stage: Rc<Cell<Option<Bounds<Pixels>>>>) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            // The nodes over the board were placed for the room of the frame before: draw once more for a new one.
            if stage.get() != Some(bounds) {
                stage.set(Some(bounds));
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// The board and Sid on it, painted behind the rest of the screen in the room the stage left (`place`).
pub(crate) fn board(board: Board, stage: Rc<Cell<Option<Bounds<Pixels>>>>) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, cx| {
            // Read as it is painted: the stage's room in this frame, which every element has its place in by now.
            if let Some(bounds) = stage.get() {
                paint_board(&board, bounds, window);
                paint_sid(&board, bounds, window, cx);
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

/// Sid in the middle of the board, as big as his breath has him.
fn paint_sid(board: &Board, bounds: Bounds<Pixels>, window: &mut Window, cx: &App) {
    let (w, h) = (
        bounds.size.width.to_f64() as f32,
        bounds.size.height.to_f64() as f32,
    );
    let (scale, dx, dy) = geometry::fit(w, h);
    let side = SID_RADIUS * 2.0 * scale * board.breath;
    let (x, y) = (
        bounds.origin.x.to_f64() as f32 + dx + SID.0 * scale,
        bounds.origin.y.to_f64() as f32 + dy + SID.1 * scale,
    );
    let at = Bounds::new(
        point(px(x - side / 2.0), px(y - side / 2.0)),
        size(px(side), px(side)),
    );
    let _ = window.paint_svg(
        at,
        format!("{ASSET_PREFIX}mark").into(),
        TransformationMatrix::unit(),
        board.theme.ink.into(),
        cx,
    );
}

fn paint_board(board: &Board, bounds: Bounds<Pixels>, window: &mut Window) {
    let (w, h) = (
        bounds.size.width.to_f64() as f32,
        bounds.size.height.to_f64() as f32,
    );
    let (left, top) = (
        bounds.origin.x.to_f64() as f32,
        bounds.origin.y.to_f64() as f32,
    );
    let (scale, dx, dy) = geometry::fit(w, h);
    let at = |p: (f32, f32)| (left + dx + p.0 * scale, top + dy + p.1 * scale);
    let theme = board.theme;
    let (cx, cy) = at(SID);

    // The grid, fading away from Sid.
    let step = 26.0_f32;
    let (reach_x, reach_y) = (BOARD.0 * scale * 0.56, BOARD.1 * scale * 0.62);
    let mut y = cy - (reach_y / step).floor() * step;
    while y < cy + reach_y {
        let mut x = cx - (reach_x / step).floor() * step;
        while x < cx + reach_x {
            let far = (((x - cx) / reach_x).powi(2) + ((y - cy) / reach_y).powi(2)).sqrt();
            let alpha = 0.16 * (1.0 - far).clamp(0.0, 1.0);
            if alpha > 0.01 {
                window.paint_quad(fill(
                    Bounds::new(point(px(x - 0.75), px(y - 0.75)), size(px(1.5), px(1.5))),
                    theme.neu_alpha(alpha),
                ));
            }
            x += step;
        }
        y += step;
    }

    let lines: Vec<Vec<(f32, f32)>> = board
        .traces
        .iter()
        .map(|trace| {
            let mut points: Vec<(f32, f32)> = trace.points.iter().map(|point| at(*point)).collect();
            // A trunk runs on across the gap to the panel beside the board.
            match trace.reach {
                Some(true) => {
                    if let Some(last) = points.last_mut() {
                        last.0 = left + w + GAP;
                    }
                }
                Some(false) => {
                    if let Some(first) = points.first_mut() {
                        first.0 = left - GAP;
                    }
                }
                None => {}
            }
            points
        })
        .collect();
    let widths: Vec<f32> = board.traces.iter().map(|trace| trace.width).collect();
    let mut strokes = board.strokes.borrow_mut();
    let paths = strokes.traces(&lines, &widths, CORNER * scale, rounded);
    for ((trace, points), path) in board.traces.iter().zip(&lines).zip(paths) {
        if let Some(path) = path {
            window.paint_path(path.clone(), trace.color);
        }
        if let Some(back) = trace.flow {
            let part = if board.calm {
                0.5
            } else {
                ((board.now_ms % FLOW_MS) / FLOW_MS) as f32
            };
            let mut along = FLOW_GAP * if back { 1.0 - part } else { part };
            let total = geometry::length(points);
            while along < total {
                if let Some((x, y)) = geometry::along(points, along) {
                    dot(window, x, y, trace.width + 1.2, theme.acc);
                }
                along += FLOW_GAP;
            }
        }
    }

    // The ring round Sid: where the traces end, and what he is doing.
    let radius = RING * scale;
    let t = if board.calm {
        0.0
    } else {
        (board.now_ms * 0.001) as f32
    };
    let (period, color, arcs) = match board.ring {
        Ring::Idle => (9.0, theme.accm, 1),
        Ring::Working => (2.2, theme.acc, 1),
        Ring::NeedsYou => (12.0, theme.acc, 3),
        Ring::Waiting => (12.0, theme.warn, 3),
    };
    // The segments stay where they were built; turning gives each the colour of the place it has come to.
    let shift = strokes::shift(t / period);
    let colour_at = |f: f32| {
        let alpha = if arcs == 3 {
            let part = (f * 3.0).fract();
            if part < 0.26 { 1.0 } else { 0.0 }
        } else if (0.58..=0.94).contains(&f) {
            if f <= 0.84 {
                (f - 0.58) / 0.26
            } else {
                1.0 - (f - 0.84) / 0.10
            }
        } else {
            0.0
        };
        Rgba {
            a: color.a * alpha,
            ..color
        }
    };
    for (place, segment) in strokes.ring(cx, cy, radius, 2.5).iter().enumerate() {
        let col = colour_at(strokes::colour_at(place, shift));
        if col.a <= 0.005 {
            continue;
        }
        if let Some(path) = segment {
            window.paint_path(path.clone(), col);
        }
    }
}

/// A filled dot.
fn dot(window: &mut Window, x: f32, y: f32, radius: f32, color: Rgba) {
    let mut quad = fill(
        Bounds::new(
            point(px(x - radius), px(y - radius)),
            size(px(radius * 2.0), px(radius * 2.0)),
        ),
        color,
    );
    quad.corner_radii = Corners::all(px(radius));
    window.paint_quad(quad);
}

/// The stroke through `points` with its corners rounded, as far as the runs beside each corner allow.
fn rounded(points: &[(f32, f32)], width: f32, corner: f32) -> Option<Path<Pixels>> {
    let first = *points.first()?;
    let last = *points.last()?;
    let to = |p: (f32, f32)| point(px(p.0), px(p.1));
    let toward = |from: (f32, f32), to: (f32, f32), by: f32| {
        let run = (to.0 - from.0).hypot(to.1 - from.1).max(0.001);
        (
            from.0 + (to.0 - from.0) / run * by,
            from.1 + (to.1 - from.1) / run * by,
        )
    };
    let mut path = PathBuilder::stroke(px(width));
    path.move_to(to(first));
    for at in 1..points.len().saturating_sub(1) {
        let (before, here, after) = (points[at - 1], points[at], points[at + 1]);
        let room = geometry::length(&[before, here]).min(geometry::length(&[here, after])) / 2.0;
        let by = corner.min(room);
        path.line_to(to(toward(here, before, by)));
        path.curve_to(to(toward(here, after, by)), to(here));
    }
    path.line_to(to(last));
    path.build().ok()
}
