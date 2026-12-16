//! The board's strokes, kept between frames (docs/ui-cpu.md, step 2). Building a stroke tessellates it on the CPU.
//! The traces change only with the board's room and what it shows, and the ring only with its room, so a frame
//! paints what an earlier frame built. The ring turns by giving its segments other colours, not by moving them.

use std::{
    collections::hash_map::DefaultHasher,
    f32::consts::{FRAC_PI_2, TAU},
    hash::{Hash, Hasher},
};

use gpui::{Path, PathBuilder, Pixels, point, px};

/// The segments the ring is drawn in, and so the steps it turns in: 5° each.
pub(crate) const SEGMENTS: usize = 72;

/// Strokes built, one for each trace or segment; none for one too short to stroke.
type Built = Vec<Option<Path<Pixels>>>;

#[derive(Default)]
pub(crate) struct Strokes {
    /// The traces' strokes, under the key of what they were built from.
    traces: Option<(u64, Built)>,
    /// The ring's segments, under its centre, radius and thickness.
    ring: Option<([u32; 4], Built)>,
    /// How many strokes were built, for the tests.
    built: usize,
}

impl Strokes {
    /// The strokes of traces drawn through `points` (one list per trace), each `width` wide, with corners rounded
    /// by `corner`. They are built when any of these differ from the frame before.
    pub(crate) fn traces(
        &mut self,
        points: &[Vec<(f32, f32)>],
        widths: &[f32],
        corner: f32,
        build: impl Fn(&[(f32, f32)], f32, f32) -> Option<Path<Pixels>>,
    ) -> &[Option<Path<Pixels>>] {
        let key = traces_key(points, widths, corner);
        if self.traces.as_ref().is_none_or(|(known, _)| *known != key) {
            let paths = points
                .iter()
                .zip(widths)
                .map(|(points, width)| build(points, *width, corner))
                .collect::<Vec<_>>();
            self.built += paths.len();
            self.traces = Some((key, paths));
        }
        self.traces.as_ref().map_or(&[], |(_, paths)| paths)
    }

    /// The ring's segments round `(cx, cy)`, in their places from the top, clockwise. Built for a new room.
    pub(crate) fn ring(
        &mut self,
        cx: f32,
        cy: f32,
        radius: f32,
        thickness: f32,
    ) -> &[Option<Path<Pixels>>] {
        let key = [cx, cy, radius, thickness].map(f32::to_bits);
        if self.ring.as_ref().is_none_or(|(known, _)| *known != key) {
            let step = TAU / SEGMENTS as f32;
            let segments = (0..SEGMENTS)
                .map(|place| {
                    let from = -FRAC_PI_2 + place as f32 * step;
                    // A slight overlap avoids hairline seams.
                    let to = from + step * 1.15;
                    let mut stroke = PathBuilder::stroke(px(thickness));
                    stroke.move_to(point(
                        px(cx + radius * from.cos()),
                        px(cy + radius * from.sin()),
                    ));
                    stroke.line_to(point(
                        px(cx + radius * to.cos()),
                        px(cy + radius * to.sin()),
                    ));
                    stroke.build().ok()
                })
                .collect::<Vec<_>>();
            self.built += SEGMENTS;
            self.ring = Some((key, segments));
        }
        self.ring.as_ref().map_or(&[], |(_, segments)| segments)
    }
}

/// How many segments round the ring has turned after `turns` turns.
pub(crate) fn shift(turns: f32) -> usize {
    (turns.rem_euclid(1.0) * SEGMENTS as f32).round() as usize % SEGMENTS
}

/// Where along the ring, from 0 to 1, the colour of the segment at `place` is taken from once it has turned by `shift`.
pub(crate) fn colour_at(place: usize, shift: usize) -> f32 {
    ((place + SEGMENTS - shift) % SEGMENTS) as f32 / SEGMENTS as f32
}

fn traces_key(points: &[Vec<(f32, f32)>], widths: &[f32], corner: f32) -> u64 {
    let mut hasher = DefaultHasher::new();
    corner.to_bits().hash(&mut hasher);
    for (points, width) in points.iter().zip(widths) {
        width.to_bits().hash(&mut hasher);
        points.len().hash(&mut hasher);
        for (x, y) in points {
            (x.to_bits(), y.to_bits()).hash(&mut hasher);
        }
    }
    points.len().hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(points: &[(f32, f32)], width: f32, _corner: f32) -> Option<Path<Pixels>> {
        let mut stroke = PathBuilder::stroke(px(width));
        stroke.move_to(point(px(points[0].0), px(points[0].1)));
        for (x, y) in &points[1..] {
            stroke.line_to(point(px(*x), px(*y)));
        }
        stroke.build().ok()
    }

    #[test]
    fn traces_are_built_again_only_when_they_or_the_room_change() {
        let mut strokes = Strokes::default();
        let points = vec![
            vec![(0., 0.), (40., 0.), (40., 30.)],
            vec![(5., 5.), (5., 60.)],
        ];
        let widths = [1.5, 2.];
        assert_eq!(strokes.traces(&points, &widths, 6., line).len(), 2);
        assert_eq!(strokes.built, 2);
        for _ in 0..10 {
            strokes.traces(&points, &widths, 6., line);
        }
        assert_eq!(
            strokes.built, 2,
            "the same traces in the same room are kept"
        );
        let moved = vec![vec![(0., 0.), (40., 0.), (40., 31.)], points[1].clone()];
        strokes.traces(&moved, &widths, 6., line);
        assert_eq!(strokes.built, 4);
        strokes.traces(&moved, &widths, 7., line);
        assert_eq!(
            strokes.built, 6,
            "a new room rounds the corners by another length"
        );
    }

    #[test]
    fn the_ring_is_built_once_for_its_room() {
        let mut strokes = Strokes::default();
        assert_eq!(strokes.ring(100., 80., 40., 2.5).len(), SEGMENTS);
        strokes.ring(100., 80., 40., 2.5);
        assert_eq!(strokes.built, SEGMENTS);
        strokes.ring(100., 90., 40., 2.5);
        assert_eq!(strokes.built, 2 * SEGMENTS);
    }

    #[test]
    fn turning_the_ring_moves_its_colours_round_its_segments() {
        assert_eq!(shift(0.), 0);
        assert_eq!(shift(0.25), 18);
        assert_eq!(shift(1.0), 0);
        assert_eq!(shift(2.5), 36);
        // Unturned, each place shows its own colour.
        assert_eq!(colour_at(10, 0), 10. / 72.);
        // A quarter turn on, the place 18 segments further shows what place 0 showed.
        assert_eq!(colour_at(18, 18), 0.);
        assert_eq!(colour_at(0, 18), 54. / 72.);
    }
}
