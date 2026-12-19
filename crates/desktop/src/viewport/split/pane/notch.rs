//! The notch of a pane in a split view, as Chrome's has it: the page gives up the corner at its
//! bottom right, the pane's ring steps in round the cut, and the chip stands in it, a × alone on the
//! pane in front, the site's mark, its name and a × on the other. This is the geometry: what the ring
//! and the page's own edge follow, and how wide the cut is. The page's window is cut by the engine
//! (`engine_cef::Notch`, a Mac's); Sid draws the rest below it, where the cut lets it show.

use engine_cef::{Notch, Viewport};

/// How tall the cut is: from where the ring steps in to the foot of the pane's frame.
pub(super) const HEIGHT: f32 = 28.;
/// How round the ring is at the cut's three corners.
pub(super) const RADIUS: f32 = 10.;
/// What a chip holds besides the site's name, from left to right: the room before the site's mark,
/// the mark, the room between it and the name and between the name and the ×, the × and the room
/// after it.
pub(super) const PAD_LEFT: f32 = 10.;
const MARK: f32 = 14.;
pub(super) const GAP: f32 = 6.;
pub(super) const CLOSE: f32 = 20.;
pub(super) const PAD_RIGHT: f32 = 7.;
/// How wide the cut is round a × alone: the × with the room after it on both sides.
pub(super) const CLOSE_ONLY: f32 = CLOSE + 2. * PAD_RIGHT;
/// What a cut has round a name besides the name.
pub(super) const BESIDE_NAME: f32 = PAD_LEFT + MARK + GAP + GAP + CLOSE + PAD_RIGHT;
/// How much of a pane's width, at least, is left of it beside the cut.
const NOT_CUT: f32 = 40.;

/// How wide the cut is for a chip: round a × alone (`name` none), or round the site's mark, a name
/// `name` wide and the ×; never more than the frame (`frame`, how wide it is) leaves for it.
pub(super) fn width(name: Option<f32>, frame: f32) -> f32 {
    let room = (frame - NOT_CUT).max(CLOSE_ONLY);
    match name {
        None => CLOSE_ONLY,
        Some(name) => (BESIDE_NAME + name.max(0.).ceil())
            .max(CLOSE_ONLY)
            .min(room),
    }
}

/// The points of an outline, which are corners and the arcs between them.
struct Trace(Vec<(f32, f32)>);

impl Trace {
    /// An arc of the circle round `center`, from the angle `from` to `to`, which are degrees from the
    /// top, clockwise (the top is 0, the right 90, the bottom 180 and the left 270). The straight
    /// edges between arcs are the lines from the end of one to the start of the next.
    fn arc(&mut self, center: (f32, f32), radius: f32, from: f32, to: f32) {
        let steps = ((to - from).abs() / 90. * 12.).ceil().max(1.) as usize;
        for step in 0..=steps {
            let angle = (from + (to - from) * step as f32 / steps as f32).to_radians();
            self.0.push((
                center.0 + radius * angle.sin(),
                center.1 - radius * angle.cos(),
            ));
        }
    }
}

/// The outline of a frame `width` by `height` with a cut `cut` wide at its bottom right, drawn
/// `inset` inside the frame's own edge, clockwise from the left of its top left corner. Its corners
/// are round: the frame's own by `outer` less the inset, the cut's two outer corners by `RADIUS`
/// less it, and the cut's inner corner, which the outline goes round the other way, by `RADIUS` and
/// the inset. The ring is this at half its width, and the page this at the margin, so the page is
/// the same distance from the ring all the way round.
pub(super) fn outline(
    width: f32,
    height: f32,
    cut: f32,
    outer: f32,
    inset: f32,
) -> Vec<(f32, f32)> {
    let (column, step) = (width - cut, height - HEIGHT);
    let mut trace = Trace(Vec::new());
    trace.arc((outer, outer), outer - inset, 270., 360.);
    trace.arc((width - outer, outer), outer - inset, 0., 90.);
    trace.arc((width - RADIUS, step - RADIUS), RADIUS - inset, 90., 180.);
    trace.arc((column + RADIUS, step + RADIUS), RADIUS + inset, 0., -90.);
    trace.arc(
        (column - RADIUS, height - RADIUS),
        RADIUS - inset,
        90.,
        180.,
    );
    trace.arc((outer, height - outer), outer - inset, 180., 270.);
    trace.0
}

/// What the engine is told of the page, whose rectangle in the window is `page`: it gives up its
/// bottom right corner from `cut` in and `HEIGHT` up, as round as the page is `margin` inside the
/// ring (`outline`): its concave corner by `RADIUS` and the margin, and the two corners where the
/// cut meets its edges by `RADIUS` less it.
pub(super) fn page_notch(page: Viewport, cut: f32, margin: f32) -> Notch {
    Notch {
        x: page.x + page.width - cut.round() as i32,
        y: page.y + page.height - HEIGHT.round() as i32,
        radius: (RADIUS + margin).round() as i32,
        ear: (RADIUS - margin).round() as i32,
    }
}

#[cfg(test)]
mod tests;
