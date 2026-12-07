//! The strokes of a path, and their thresholds.

use super::*;

/// The shortest drag, in pixels, that counts as a gesture, and the stroke a direction must make.
pub const DEFAULT_THRESHOLD: u16 = 24;
pub const MIN_THRESHOLD: u16 = 10;
pub const MAX_THRESHOLD: u16 = 120;
/// The most strokes a gesture has.
pub const MAX_STROKES: usize = 2;

/// A direction of the pointer, as a stroke of a gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl Direction {
    pub const ALL: [Self; 4] = [Self::Left, Self::Right, Self::Up, Self::Down];

    pub fn key(self) -> char {
        match self {
            Self::Left => 'L',
            Self::Right => 'R',
            Self::Up => 'U',
            Self::Down => 'D',
        }
    }

    pub fn from_key(key: char) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|direction| direction.key() == key)
    }

    /// The arrow that shows it.
    pub fn arrow(self) -> char {
        match self {
            Self::Left => '←',
            Self::Right => '→',
            Self::Up => '↑',
            Self::Down => '↓',
        }
    }
}

/// The strokes of a path, from the points the pointer went through (page pixels, y down). A stroke
/// is a move of at least `stroke` pixels along one axis, clear of the other: a diagonal waits until
/// it is one or the other. A direction after itself is the same stroke. At most `MAX_STROKES`.
pub fn recognize(points: &[(f64, f64)], stroke: f64) -> Vec<Direction> {
    let mut strokes: Vec<Direction> = Vec::new();
    let Some(&first) = points.first() else {
        return strokes;
    };
    let stroke = stroke.max(1.);
    let mut anchor = first;
    for &point in &points[1..] {
        let (dx, dy) = (point.0 - anchor.0, point.1 - anchor.1);
        let (along, across) = if dx.abs() >= dy.abs() {
            (dx.abs(), dy.abs())
        } else {
            (dy.abs(), dx.abs())
        };
        if along < stroke {
            continue;
        }
        // Too diagonal to say: keep going until it is clear.
        if across > along * 0.6 {
            continue;
        }
        let direction = if dx.abs() >= dy.abs() {
            if dx < 0. {
                Direction::Left
            } else {
                Direction::Right
            }
        } else if dy < 0. {
            Direction::Up
        } else {
            Direction::Down
        };
        if strokes.last() != Some(&direction) {
            if strokes.len() == MAX_STROKES {
                // A third stroke is a wobble, not a gesture.
                return Vec::new();
            }
            strokes.push(direction);
        }
        anchor = point;
    }
    strokes
}

/// How a gesture is written: its strokes' letters, `L`, `DR`.
pub fn key_of(strokes: &[Direction]) -> String {
    strokes.iter().map(|direction| direction.key()).collect()
}
