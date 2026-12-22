//! The lines of a page as a person reads them, from where its words stand. A PDF holds no lines, and what reads one gives
//! its words in an order of its own: the dates at the right edge after everything at the left, the cells of a table down
//! their columns, a line of Korean in pieces. Here they are put together by their places. What stands side by side is one
//! line, its parts a tab apart, and columns of running text stay one after the other.

mod cell;
mod page;
mod place;
mod row;
mod upright;

use cell::Block;
use page::Page;
use place::{Place, Turn, is_rtl};
use row::Row;

/// A word on the page: its letters, and the box around them in the page's points, `y` upwards.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Word {
    pub(super) text: String,
    pub(super) left: f64,
    pub(super) bottom: f64,
    pub(super) right: f64,
    pub(super) top: f64,
    /// Which line of the PDF's reader holds it. The words of one line have a space between them.
    pub(super) line: usize,
}

/// The words of the page, a line a line, and with them the `marks` that were put on it, each at its place. `quarters` is how
/// many quarter turns to the right the page is shown by, which only a page whose words say nothing of their own direction
/// is read by.
pub(super) fn lines(words: &[Word], marks: &[Word], quarters: usize) -> String {
    let turn = direction(words).unwrap_or(Turn::of_page(quarters));
    let mut page = Page::default();
    for cells in cell::straightened(blocks(rows(words, turn))) {
        page.take(cells);
    }
    let mut marks: Vec<(&Word, Place)> = marks
        .iter()
        .map(|mark| (mark, turn.applied(mark)))
        .collect();
    marks.sort_by(|(_, one), (_, other)| one.top.total_cmp(&other.top));
    for (mark, place) in marks {
        page.stand(Row::alone(mark.text.clone(), place));
    }
    written(&page.in_order())
}

/// Which way most lines of the page run: from where their first words stand to where their last ones do.
fn direction(words: &[Word]) -> Option<Turn> {
    let mut lengths = [0.; 4];
    for line in words.chunk_by(|one, next| one.line == next.line) {
        if let Some((turn, length)) = own_direction(line) {
            lengths[turn as usize] += length;
        }
    }
    let longest = Turn::ALL
        .into_iter()
        .max_by(|one, other| lengths[*one as usize].total_cmp(&lengths[*other as usize]))?;
    (lengths[longest as usize] > 0.).then_some(longest)
}

/// Which way one line runs, and how far; none for a single word, and for a line that runs aslant.
fn own_direction(line: &[Word]) -> Option<(Turn, f64)> {
    let ([first, .., last], text) = (line, line.iter().map(|word| word.text.as_str())) else {
        return None;
    };
    let middle = |word: &Word| ((word.left + word.right) / 2., (word.bottom + word.top) / 2.);
    let ((x, y), (to_x, to_y)) = (middle(first), middle(last));
    // Letters that are written from right to left begin where the others end.
    let sign = if is_rtl(text) { -1. } else { 1. };
    let (along, up) = ((to_x - x) * sign, (to_y - y) * sign);
    if along.abs() > 2. * up.abs() {
        Some((
            if along > 0. { Turn::Right } else { Turn::Left },
            along.abs(),
        ))
    } else if up.abs() > 2. * along.abs() {
        Some((if up > 0. { Turn::Up } else { Turn::Down }, up.abs()))
    } else {
        None
    }
}

/// The rows the words make when they are followed as they are given: a word that stands beside the one before it goes on
/// with its row, whatever the reader made of it.
fn rows(words: &[Word], turn: Turn) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let lines: Vec<&[Word]> = words.chunk_by(|one, next| one.line == next.line).collect();
    let mut at = 0;
    while let Some(line) = lines.get(at) {
        let stacked = upright::count(&lines[at..], turn);
        if stacked > 0 {
            rows.extend(upright::rows(&lines[at..at + stacked], turn));
            at += stacked;
            continue;
        }
        at += 1;
        let boxes: Vec<Place> = line.iter().map(|word| turn.applied(word)).collect();
        let own = own_direction(line).map_or(turn, |(own, _)| own);
        if own != turn || is_upended(line, &boxes) {
            rows.push(aside(line, &boxes));
            continue;
        }
        for part in row::parts(line, &boxes) {
            let left = match rows.last_mut() {
                Some(row) => row.goes_on_with(part),
                None => Some(part),
            };
            rows.extend(left.map(Row::new));
        }
    }
    rows
}

/// A line that runs another way than the page does: its words, and nothing else beside them.
fn aside(line: &[Word], boxes: &[Place]) -> Row {
    let words: Vec<&str> = line.iter().map(|word| word.text.as_str()).collect();
    let place = boxes.iter().copied().reduce(Place::with);
    Row::aside(words.join(" "), place.unwrap_or(Place::NOWHERE))
}

/// Whether a single word stands on its end beside lines that lie: a note in the margin, a stamp along the page's edge.
fn is_upended(line: &[Word], boxes: &[Place]) -> bool {
    matches!((line, boxes), ([word], [place]) if place.height() > 2. * place.width() && word.text.chars().count() >= 4)
}

/// The rows that stand under each other, one below the last: a column, or a run of lines over the whole page.
fn blocks(rows: Vec<Row>) -> Vec<Block> {
    let mut blocks: Vec<Block> = Vec::new();
    for row in rows {
        match blocks.last_mut().filter(|block| block.goes_on_with(&row)) {
            Some(block) => block.push(row),
            None => blocks.push(Block::new(row)),
        }
    }
    blocks
}

/// The rows as text, with an empty line where there is more room between two of them than there is between the lines of a
/// paragraph.
fn written(rows: &[Row]) -> String {
    let gap = |pair: &[Row]| pair[1].place().top - pair[0].place().bottom;
    let mut gaps: Vec<f64> = rows.windows(2).map(gap).filter(|gap| *gap >= 0.).collect();
    gaps.sort_by(f64::total_cmp);
    // The closer ones are those within paragraphs, also on a page of a few lines that has more room than text.
    let usual = gaps.get(gaps.len() / 4).copied().unwrap_or(0.);
    let mut out = String::new();
    for (at, row) in rows.iter().enumerate() {
        if at > 0 {
            let above = &rows[at - 1];
            let height = row.place().height().min(above.place().height());
            let before = gap(&rows[at - 1..=at]);
            // Another column begins higher up the page; lines that are written downwards all do.
            let parted = before < -height || before > (0.6 * height).max(1.5 * usual);
            let parted = parted && !(row.aside && above.aside);
            out.push_str(if parted { "\n\n" } else { "\n" });
        }
        out.push_str(&row.text());
    }
    out
}

#[cfg(test)]
mod tests;
