//! Where a word stands, turned so that its page reads from left to right and downwards.

use super::Word;

/// Which way the lines of a page run, in the page's own directions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Turn {
    /// As most pages do.
    Right,
    Up,
    /// The page is upside down.
    Left,
    Down,
}

impl Turn {
    pub(super) const ALL: [Self; 4] = [Self::Right, Self::Up, Self::Left, Self::Down];

    /// The way lines run on a page that reads upright when it is shown turned to the right by so many quarters.
    pub(super) fn of_page(quarters: usize) -> Self {
        Self::ALL[quarters % 4]
    }

    /// The box of a word as it is when the page is turned to be read.
    pub(super) fn applied(self, word: &Word) -> Place {
        let (left, right, top, bottom) = match self {
            Self::Right => (word.left, word.right, -word.top, -word.bottom),
            Self::Up => (word.bottom, word.top, word.left, word.right),
            Self::Left => (-word.right, -word.left, word.bottom, word.top),
            Self::Down => (-word.top, -word.bottom, -word.right, -word.left),
        };
        // A broken page gives boxes that are nowhere, or as large as a town: their words are kept, by their order alone.
        let sound = [left, right, top, bottom]
            .iter()
            .all(|side| side.abs() < FARTHEST);
        if sound {
            Place {
                left,
                right,
                top,
                bottom,
            }
        } else {
            Place::NOWHERE
        }
    }
}

/// Farther from its corner than this no page reaches: a page is at most 14,400 points long.
const FARTHEST: f64 = 100_000.;

/// A box on the page as it is read: `y` grows downwards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Place {
    pub(super) left: f64,
    pub(super) right: f64,
    pub(super) top: f64,
    pub(super) bottom: f64,
}

impl Place {
    pub(super) const NOWHERE: Self = Self {
        left: 0.,
        right: 0.,
        top: 0.,
        bottom: 0.,
    };

    pub(super) fn width(&self) -> f64 {
        self.right - self.left
    }

    /// Never nothing, since other lengths are measured by it.
    pub(super) fn height(&self) -> f64 {
        (self.bottom - self.top).max(0.1)
    }

    /// The box around both.
    pub(super) fn with(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            right: self.right.max(other.right),
            top: self.top.min(other.top),
            bottom: self.bottom.max(other.bottom),
        }
    }

    /// The room between two boxes that stand side by side; below nothing when one is over the other.
    pub(super) fn gap(&self, other: &Self) -> f64 {
        (other.left - self.right).max(self.left - other.right)
    }

    /// Whether both stand on one line: they share half the height of the lower one, as a small raised sign does with the
    /// word it stands at.
    pub(super) fn on_line_with(&self, other: &Self) -> bool {
        let shared = self.bottom.min(other.bottom) - self.top.max(other.top);
        shared >= 0.5 * self.height().min(other.height())
    }

    /// Whether both stand level, by their tops, their middles or their feet, as the parts of one line do however far apart
    /// they are. Two lines of columns that lie beside each other share some height by chance, and are not level.
    pub(super) fn is_level_with(&self, other: &Self, within: f64) -> bool {
        let (top, bottom) = (self.top - other.top, self.bottom - other.bottom);
        let least = top.abs().min(bottom.abs()).min((top + bottom).abs() / 2.);
        self.on_line_with(other) && least <= within * self.height().min(other.height())
    }
}

/// Whether most letters of these words are written from right to left.
pub(super) fn is_rtl<'a>(words: impl IntoIterator<Item = &'a str>) -> bool {
    let (mut rtl, mut others) = (0, 0);
    for letter in words.into_iter().flat_map(str::chars) {
        match letter {
            '\u{590}'..='\u{8FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}' => rtl += 1,
            letter if letter.is_alphabetic() => others += 1,
            _ => {}
        }
    }
    rtl > others
}
