//! One line of a page: the words that stand together on it, and the parts that stand apart.

use super::{Place, Word, is_rtl};

/// How much room stands between two parts of a line that are no neighbours, in heights of the lower one: at least the first,
/// which is more than the space of a typewriter's letters, and always the second. Between them the line itself says: where
/// its other words stand as far from each other, it was spread to fill its width.
const APART: f64 = 0.65;
const FAR_APART: f64 = 1.;
/// The least room that is a space, in the same measure. Less stands between two pieces of one word.
const SPACE: f64 = 0.12;
/// How far off the same height two parts of one line may be.
pub(super) const LEVEL_ALONE: f64 = 0.35;

/// Words that stand together on a line.
#[derive(Clone, Debug)]
pub(super) struct Part {
    text: String,
    pub(super) place: Place,
}

/// What stands on one line, its parts far from each other.
#[derive(Clone, Debug)]
pub(super) struct Row {
    parts: Vec<Part>,
    /// It does not run the way the page does, and is no line of it.
    pub(super) aside: bool,
}

/// The parts of one line of the PDF's reader, which has put words into it that stand far apart. They come in the order the
/// line is read.
pub(super) fn parts(line: &[Word], boxes: &[Place]) -> Vec<Part> {
    let mut order: Vec<usize> = (0..line.len()).collect();
    order.sort_by(|one, other| boxes[*one].left.total_cmp(&boxes[*other].left));
    let room = |pair: &[usize]| room(&boxes[pair[0]], &boxes[pair[1]]);
    let apart = apart(order.windows(2).map(room).collect());
    let mut groups: Vec<(Place, Vec<usize>)> = Vec::new();
    for at in order {
        match groups.last_mut() {
            Some((all, group)) if self::room(all, &boxes[at]) <= apart => {
                *all = all.with(boxes[at]);
                group.push(at);
            }
            _ => groups.push((boxes[at], vec![at])),
        }
    }
    if is_rtl(line.iter().map(|word| word.text.as_str())) {
        groups.reverse();
    }
    let part = |(place, mut group): (Place, Vec<usize>)| {
        // Words of two directions on one line are kept in the order they are said, which is not the one they stand in.
        group.sort_unstable();
        let words: Vec<&str> = group.iter().map(|at| line[*at].text.as_str()).collect();
        Part {
            text: words.join(" "),
            place,
        }
    };
    groups.into_iter().map(part).collect()
}

/// The room between two neighbours on a line, in heights of the lower one.
fn room(one: &Place, other: &Place) -> f64 {
    one.gap(other) / one.height().min(other.height())
}

/// How much room is more than a space on a line with this much between its words. In a line that was spread there is as much
/// between all of them.
fn apart(mut rooms: Vec<f64>) -> f64 {
    rooms.sort_by(f64::total_cmp);
    match &rooms[..] {
        [least, .., most] if most - least <= 0.1 => FAR_APART,
        [_, _, _, _, _, ..] => (2. * rooms[rooms.len() / 4]).clamp(APART, FAR_APART),
        _ => APART,
    }
}

impl Row {
    pub(super) fn new(part: Part) -> Self {
        Self {
            parts: vec![part],
            aside: false,
        }
    }

    pub(super) fn alone(text: String, place: Place) -> Self {
        Self::new(Part { text, place })
    }

    /// What does not run the way the page does. Nothing goes beside it.
    pub(super) fn aside(text: String, place: Place) -> Self {
        Self {
            aside: true,
            ..Self::alone(text, place)
        }
    }

    pub(super) fn place(&self) -> Place {
        let places = self.parts.iter().map(|part| part.place);
        places.reduce(Place::with).unwrap_or(Place::NOWHERE)
    }

    pub(super) fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// The row's parts in the order they are read.
    fn in_order(&self) -> Vec<&Part> {
        let mut parts: Vec<&Part> = self.parts.iter().collect();
        parts.sort_by(|one, other| one.place.left.total_cmp(&other.place.left));
        if self.is_rtl() {
            parts.reverse();
        }
        parts
    }

    /// Where the row begins to be read.
    pub(super) fn begins(&self) -> Place {
        self.in_order()[0].place
    }

    pub(super) fn text(&self) -> String {
        let mut out = String::new();
        for part in self.in_order() {
            if !out.is_empty() {
                out.push(if is_mark(&out) { ' ' } else { '\t' });
            }
            out.push_str(&part.text);
        }
        out
    }

    /// How many words it has. Chinese and Japanese are written without spaces: about two letters are a word there.
    pub(super) fn words(&self) -> usize {
        let text = self.text();
        let letters = text
            .chars()
            .filter(|letter| ('\u{3040}'..='\u{9FFF}').contains(letter));
        text.split_whitespace().count().max(letters.count() / 2)
    }

    pub(super) fn is_rtl(&self) -> bool {
        is_rtl(self.parts.iter().map(|part| part.text.as_str()))
    }

    /// Takes the part in when it stands on this line, beside what is there; else gives it back.
    pub(super) fn goes_on_with(&mut self, part: Part) -> Option<Part> {
        let level = |near: &Part| near.place.is_level_with(&part.place, LEVEL_ALONE);
        let near = self.nearest(&part.place).map(|near| &self.parts[near]);
        if self.aside || !near.is_some_and(level) {
            return Some(part);
        }
        self.join(part);
        None
    }

    /// The part that stands nearest to a place that is free on this line; none when something stands there.
    fn nearest(&self, place: &Place) -> Option<usize> {
        let rooms: Vec<f64> = self
            .parts
            .iter()
            .map(|part| room(&part.place, place))
            .collect();
        if rooms.iter().any(|room| *room < -0.5) {
            return None;
        }
        (0..rooms.len()).min_by(|one, other| rooms[*one].total_cmp(&rooms[*other]))
    }

    /// Puts a part on the line: onto the one it touches, or beside them all.
    pub(super) fn join(&mut self, part: Part) {
        let texts = self.parts.iter().map(|part| part.text.as_str());
        let rtl = is_rtl(texts.chain([part.text.as_str()]));
        let near = self.nearest(&part.place).map(|at| &mut self.parts[at]);
        let Some(near) = near.filter(|near| room(&near.place, &part.place) <= APART) else {
            self.parts.push(part);
            return;
        };
        let space = if room(&near.place, &part.place) > SPACE {
            " "
        } else {
            ""
        };
        let follows = (part.place.left >= near.place.left) != rtl;
        near.text = if follows {
            format!("{}{space}{}", near.text, part.text)
        } else {
            format!("{}{space}{}", part.text, near.text)
        };
        near.place = near.place.with(part.place);
    }

    /// Joins every part of another row to this one.
    pub(super) fn join_all(&mut self, row: Row) {
        for part in row.parts {
            self.join(part);
        }
    }

    /// Puts another row on this line as parts of its own, however close it stands.
    pub(super) fn put_beside(&mut self, row: Row) {
        self.parts.extend(row.parts);
    }

    /// The row as if it stood this much lower on the page.
    pub(super) fn lowered(mut self, by: f64) -> Self {
        for part in &mut self.parts {
            part.place.top += by;
            part.place.bottom += by;
        }
        self
    }

    /// Whether the other row stands level with this one, and beside it.
    pub(super) fn is_level_with(&self, other: &Row, within: f64) -> bool {
        let free = |part: &Part| self.nearest(&part.place).is_some();
        let level = |one: &Part| {
            let level = |part: &Part| one.place.is_level_with(&part.place, within);
            other.parts.iter().any(level)
        };
        !self.aside && !other.aside && other.parts.iter().all(free) && self.parts.iter().any(level)
    }
}

/// Whether a line so far is only what a list puts before its entries: a sign, or a number or a letter with a stop or a
/// bracket.
fn is_mark(text: &str) -> bool {
    let count = text
        .trim_start_matches(['(', '['])
        .trim_end_matches(['.', ')', ']']);
    if count.len() == text.len() {
        let mut signs = text.chars();
        return matches!((signs.next(), signs.next()), (Some(sign), None) if !sign.is_alphanumeric());
    }
    let number = count
        .chars()
        .all(|sign| sign.is_ascii_digit() || sign == '.');
    let roman = count.chars().all(|sign| "ivxlcIVXLC".contains(sign));
    count.len() <= 5 && (number || roman || count.chars().count() == 1)
}
