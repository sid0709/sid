//! The agent's mark: a disc of the canvas's conic gradient (`AGENT_MARK`, from `AGENT_MARK_ANGLE`),
//! with a white sparkle in its middle. GPUI draws linear gradients only, so the disc is made of
//! thin wedges, each in the colour the gradient has at its middle.

use std::f32::consts::{FRAC_PI_2, TAU};

use design_tokens::{AGENT_MARK, AGENT_MARK_ANGLE};
use gpui::{Bounds, PathBuilder, Pixels, Rgba, Window, canvas, div, point, prelude::*};

use crate::icon;

/// How many wedges the disc is made of: enough for the join of two to be out of sight.
const WEDGES: usize = 72;
/// How much wider than its place a wedge is drawn, so that two wedges never leave a hairline
/// between them.
const OVERLAP: f32 = 1.12;

/// The gradient's colour `at` (0 to 1) of the way round.
fn conic(at: f32) -> Rgba {
    let spans = (AGENT_MARK.len() - 1) as f32;
    let scaled = at.clamp(0., 1.) * spans;
    let index = (scaled.floor() as usize).min(AGENT_MARK.len() - 2);
    let part = scaled - index as f32;
    let (from, to) = (AGENT_MARK[index], AGENT_MARK[index + 1]);
    Rgba {
        r: from.r + (to.r - from.r) * part,
        g: from.g + (to.g - from.g) * part,
        b: from.b + (to.b - from.b) * part,
        a: 1.,
    }
}

fn paint(bounds: Bounds<Pixels>, turn: f32, window: &mut Window) {
    let center = bounds.center();
    let radius = bounds.size.width.min(bounds.size.height) / 2.;
    let wedge = TAU / WEDGES as f32;
    // CSS counts its angles from the top, clockwise; the plane's from the right, so a quarter turn
    // less.
    let start = (AGENT_MARK_ANGLE + turn).to_radians() - FRAC_PI_2;
    for index in 0..WEDGES {
        let from = start + wedge * index as f32;
        let to = from + wedge * OVERLAP;
        let mut path = PathBuilder::fill();
        path.move_to(center);
        path.line_to(point(
            center.x + radius * from.cos(),
            center.y + radius * from.sin(),
        ));
        path.line_to(point(
            center.x + radius * to.cos(),
            center.y + radius * to.sin(),
        ));
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, conic((index as f32 + 0.5) / WEDGES as f32));
        }
    }
}

/// The agent's mark, `size` across; `turn` is how many degrees the gradient is turned from where
/// the canvas starts it, for the mark of an agent that is at work.
pub fn agent_mark(size: Pixels, turn: f32) -> impl IntoElement {
    div()
        .relative()
        .flex_none()
        .size(size)
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| paint(bounds, turn, window),
            )
            .absolute()
            .size_full(),
        )
        .child(
            div()
                .absolute()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(icon("ui/sparkle", size * 0.5, gpui::white())),
        )
}
