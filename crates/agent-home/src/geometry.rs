//! The board's geometry (docs/full-agent-harness.md §12.4): where Sid and the resources stand, and the circuit's
//! traces between them, in the board's own units (760 by 380). The view scales the whole to the room it has.
//!
//! Resources stand in two staggered columns on each side of Sid: memory to his left, skills and apps to his right.
//! A trace leaves its resource level, turns once toward Sid and meets his ring at a pin of its own; the farther a
//! resource is from Sid's height, the closer to him it turns, so that no two traces of a side cross.

/// The board, in its own units.
pub(crate) const BOARD: (f32, f32) = (760.0, 380.0);
/// Sid's centre.
pub(crate) const SID: (f32, f32) = (380.0, 178.0);
/// Half the width of Sid's mark.
pub(crate) const SID_RADIUS: f32 = 54.0;
/// The ring round Sid, where the traces end.
pub(crate) const RING: f32 = 66.0;
/// The middle of Sid's line under him.
pub(crate) const LINE_Y: f32 = 280.0;
/// The level of the trunks to the panels beside the board.
pub(crate) const TRUNK_Y: f32 = 362.0;
/// The most resources a side shows.
pub(crate) const SLOTS: usize = 7;
/// The corner of a trace, where its runs are long enough for it.
pub(crate) const CORNER: f32 = 10.0;

/// The outer and the inner column of a side, as a distance from Sid's centre.
const COLUMNS: (f32, f32) = (296.0, 184.0);
/// Where the first turn of a side is, as a distance from Sid's centre; each step away from his height turns
/// [`LANE`] nearer.
const FIRST_TURN: f32 = 150.0;
const LANE: f32 = 18.0;

/// How far `index` of `count` is from the middle row, in rows.
fn off_middle(index: usize, count: usize) -> f32 {
    index as f32 - (count.max(1) - 1) as f32 / 2.0
}

fn pitch(count: usize) -> f32 {
    if count > 5 { 50.0 } else { 64.0 }
}

/// Where resource `index` of the `count` on a side stands.
pub(crate) fn slot(left: bool, index: usize, count: usize) -> (f32, f32) {
    let column = if index.is_multiple_of(2) {
        COLUMNS.0
    } else {
        COLUMNS.1
    };
    let x = if left { SID.0 - column } else { SID.0 + column };
    (x, SID.1 + off_middle(index, count) * pitch(count))
}

/// The points of the trace from resource `index` of the `count` on a side to Sid's ring: level from the resource,
/// one turn, level into its pin.
pub(crate) fn trace(left: bool, index: usize, count: usize) -> Vec<(f32, f32)> {
    let (x, y) = slot(left, index, count);
    let toward = if left { 1.0 } else { -1.0 };
    let off = off_middle(index, count);
    let pin = SID.1 + off * 11.0;
    let end = SID.0 - toward * RING;
    if (y - pin).abs() < 0.5 {
        return vec![(x, y), (end, pin)];
    }
    let turn = SID.0 - toward * (FIRST_TURN - off.abs().floor() * LANE);
    vec![(x, y), (turn, y), (turn, pin), (end, pin)]
}

/// The trunk between Sid's line and the panel beside the board: down from the line, one turn, level to the edge.
/// It is listed from where its flow begins: from the edge for the trunk that comes in, from Sid for the one that
/// goes out.
pub(crate) fn trunk(out: bool) -> Vec<(f32, f32)> {
    let x = if out { SID.0 + 30.0 } else { SID.0 - 30.0 };
    let edge = if out { BOARD.0 } else { 0.0 };
    let from_sid = vec![(x, LINE_Y + 12.0), (x, TRUNK_Y), (edge, TRUNK_Y)];
    if out {
        from_sid
    } else {
        from_sid.into_iter().rev().collect()
    }
}

/// How long a trace is, corner to corner.
pub(crate) fn length(points: &[(f32, f32)]) -> f32 {
    points
        .windows(2)
        .map(|pair| (pair[1].0 - pair[0].0).hypot(pair[1].1 - pair[0].1))
        .sum()
}

/// The point `distance` along a trace, or none past its end.
pub(crate) fn along(points: &[(f32, f32)], distance: f32) -> Option<(f32, f32)> {
    let mut left = distance.max(0.0);
    for pair in points.windows(2) {
        let (from, to) = (pair[0], pair[1]);
        let run = (to.0 - from.0).hypot(to.1 - from.1);
        if left <= run {
            let part = if run > 0.0 { left / run } else { 0.0 };
            return Some((
                from.0 + (to.0 - from.0) * part,
                from.1 + (to.1 - from.1) * part,
            ));
        }
        left -= run;
    }
    None
}

/// The board in a room of `width` by `height`: how much it is scaled, never up, and where its corner is.
pub(crate) fn fit(width: f32, height: f32) -> (f32, f32, f32) {
    let scale = (width / BOARD.0).min(height / BOARD.1).clamp(0.2, 1.0);
    (
        scale,
        (width - BOARD.0 * scale) / 2.0,
        (height - BOARD.1 * scale) / 2.0,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether the open segments `a` and `b`, each level or upright, cross.
    fn cross(a: ((f32, f32), (f32, f32)), b: ((f32, f32), (f32, f32))) -> bool {
        let level = |s: ((f32, f32), (f32, f32))| (s.0.1 - s.1.1).abs() < 0.01;
        let (h, v) = match (level(a), level(b)) {
            (true, false) => (a, b),
            (false, true) => (b, a),
            _ => return false,
        };
        let (x0, x1) = (h.0.0.min(h.1.0), h.0.0.max(h.1.0));
        let (y0, y1) = (v.0.1.min(v.1.1), v.0.1.max(v.1.1));
        v.0.0 > x0 + 0.01 && v.0.0 < x1 - 0.01 && h.0.1 > y0 + 0.01 && h.0.1 < y1 - 0.01
    }

    #[test]
    fn resources_stand_in_staggered_columns_inside_the_board_and_clear_of_sid() {
        for count in 1..=SLOTS {
            for left in [true, false] {
                let spots: Vec<(f32, f32)> = (0..count).map(|at| slot(left, at, count)).collect();
                for (at, spot) in spots.iter().enumerate() {
                    assert!(spot.0 > 60.0 && spot.0 < BOARD.0 - 60.0, "{count} {at}");
                    assert!(
                        spot.1 > 20.0 && spot.1 < TRUNK_Y - 24.0,
                        "{count} {at} {spot:?}"
                    );
                    assert!((spot.0 - SID.0).abs() > RING + 80.0);
                    // A neighbour is in the other column, so a label under one is not under the next.
                    if let Some(next) = spots.get(at + 1) {
                        assert!((next.0 - spot.0).abs() > 100.0 && next.1 - spot.1 >= 50.0);
                    }
                }
            }
        }
    }

    #[test]
    fn a_trace_runs_level_or_upright_from_its_resource_to_a_pin_of_its_own_on_sids_ring() {
        for count in 1..=SLOTS {
            for left in [true, false] {
                let mut pins = Vec::new();
                for at in 0..count {
                    let points = trace(left, at, count);
                    assert_eq!(points[0], slot(left, at, count));
                    let end = *points.last().expect("a trace has an end");
                    assert!(((end.0 - SID.0).abs() - RING).abs() < 0.01);
                    assert!((end.1 - SID.1).abs() < SID_RADIUS);
                    for pair in points.windows(2) {
                        let level = (pair[0].1 - pair[1].1).abs() < 0.01;
                        let upright = (pair[0].0 - pair[1].0).abs() < 0.01;
                        assert!(level || upright, "{count} {at} {points:?}");
                        // Every run is long enough to be seen between its rounded corners.
                        assert!(length(pair) >= 12.0, "{count} {at} {points:?}");
                    }
                    pins.push(end.1);
                }
                assert!(pins.windows(2).all(|pair| pair[1] - pair[0] > 8.0));
            }
        }
    }

    #[test]
    fn no_two_traces_of_a_side_cross() {
        for count in 2..=SLOTS {
            for left in [true, false] {
                let traces: Vec<Vec<(f32, f32)>> =
                    (0..count).map(|at| trace(left, at, count)).collect();
                for (a, first) in traces.iter().enumerate() {
                    for second in &traces[a + 1..] {
                        for one in first.windows(2) {
                            for other in second.windows(2) {
                                assert!(
                                    !cross((one[0], one[1]), (other[0], other[1])),
                                    "{count} {left} {first:?} {second:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_trunks_leave_sids_line_and_reach_the_boards_edges_under_every_resource() {
        let out = trunk(true);
        let back = trunk(false);
        assert_eq!(out.last(), Some(&(BOARD.0, TRUNK_Y)));
        assert_eq!(back.first(), Some(&(0.0, TRUNK_Y)));
        assert!(out[0].0 > SID.0 && back.last().expect("an end").0 < SID.0);
        for count in 1..=SLOTS {
            for at in 0..count {
                assert!(slot(true, at, count).1 + 30.0 < TRUNK_Y);
            }
        }
    }

    #[test]
    fn a_point_along_a_trace_moves_corner_to_corner_and_stops_at_its_end() {
        let points = [(0.0, 0.0), (10.0, 0.0), (10.0, 20.0)];
        assert_eq!(length(&points), 30.0);
        assert_eq!(along(&points, 0.0), Some((0.0, 0.0)));
        assert_eq!(along(&points, 5.0), Some((5.0, 0.0)));
        assert_eq!(along(&points, 20.0), Some((10.0, 10.0)));
        assert_eq!(along(&points, 30.0), Some((10.0, 20.0)));
        assert_eq!(along(&points, 31.0), None);
    }

    #[test]
    fn the_board_is_fitted_whole_and_never_enlarged() {
        assert_eq!(fit(760.0, 380.0), (1.0, 0.0, 0.0));
        let (scale, x, y) = fit(1000.0, 500.0);
        assert_eq!((scale, x, y), (1.0, 120.0, 60.0));
        let (scale, x, y) = fit(600.0, 400.0);
        assert!((scale - 600.0 / 760.0).abs() < 0.001 && x.abs() < 0.01 && y > 40.0);
    }
}
