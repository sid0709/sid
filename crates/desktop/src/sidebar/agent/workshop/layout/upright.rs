//! Letters that are written downwards, as Chinese and Japanese may be: a PDF's reader gives each as a line of its own.

use super::{Place, Turn, Word, row::Row};

/// How many of the next lines are single letters that stand under each other, as Chinese and Japanese are written from the
/// top of a page to its foot: none when they are so few that they may be the cells of a table.
pub(super) fn count(lines: &[&[Word]], turn: Turn) -> usize {
    const FEWEST: usize = 8;
    let single = |line: &&&[Word]| {
        let [word] = **line else { return false };
        let mut letters = word.text.chars();
        let letter = letters.next().filter(|_| letters.next().is_none());
        letter.is_some_and(|letter| matches!(letter, '\u{3000}'..='\u{9FFF}' | '\u{AC00}'..='\u{D7A3}' | '\u{FF00}'..='\u{FFEF}'))
    };
    let count = lines.iter().take_while(single).count();
    let follows = |pair: &[&[Word]]| {
        let (above, below) = (turn.applied(&pair[0][0]), turn.applied(&pair[1][0]));
        // Under it and close, or at the head of the next line, which stands to its left.
        let under =
            above.gap(&below) < 0. && (below.top - above.bottom).abs() <= 0.6 * above.height();
        under || below.right <= above.left && below.top < above.top
    };
    let count = if count == 0 {
        0
    } else {
        1 + lines[..count]
            .windows(2)
            .take_while(|pair| follows(pair))
            .count()
    };
    if count < FEWEST { 0 } else { count }
}

/// The lines those letters make, each a row that has nothing beside it.
pub(super) fn rows(lines: &[&[Word]], turn: Turn) -> Vec<Row> {
    let place = |line: &&[Word]| turn.applied(&line[0]);
    let column = |one: &&[Word], next: &&[Word]| place(one).gap(&place(next)) < 0.;
    let row = |letters: &[&[Word]]| {
        let text = letters.iter().map(|line| line[0].text.as_str()).collect();
        let places = letters.iter().map(place);
        Row::aside(text, places.reduce(Place::with).unwrap_or(Place::NOWHERE))
    };
    lines.chunk_by(column).map(row).collect()
}
