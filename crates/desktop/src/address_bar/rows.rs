//! Where the lines of a field of many lines break, and where the caret goes in them. Offsets are
//! bytes into the text.

use std::ops::Range;

use unicode_linebreak::linebreaks;
use unicode_segmentation::UnicodeSegmentation as _;

/// A row as the field shows it: a line of the text, or as much of one as fits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    /// What the row shows, without the newline that may end it.
    pub range: Range<usize>,
    /// The line of the text goes on in the next row.
    pub wraps: bool,
}

/// Breaks a line of the text, which holds no newline, into rows `width` wide, as the system's
/// text view does: after spaces, which may hang past the edge, or wherever else a line may
/// break, as between the syllables of Korean or after the slashes of an address. A word wider
/// than the field is broken where it runs over. `x` says where each byte of the line stands when
/// it is laid out unbroken.
pub(super) fn wrap(line: &str, width: f32, x: impl Fn(usize) -> f32) -> Vec<Range<usize>> {
    let fits =
        |from: usize, to: usize| x(from + line[from..to].trim_end().len()) - x(from) <= width;
    let mut rows = Vec::new();
    // Where the row starts, and the furthest it may break without running over.
    let (mut start, mut far) = (0, 0);
    for (end, _) in linebreaks(line) {
        while !fits(start, end) {
            if far > start {
                rows.push(start..far);
                start = far;
                continue;
            }
            // Nowhere to break: as many letters as fit, and one at the least.
            let cut = line[start..end]
                .grapheme_indices(true)
                .map(|(at, letter)| start + at + letter.len())
                .enumerate()
                .take_while(|&(count, cut)| count == 0 || x(cut) - x(start) <= width)
                .last()
                .map_or(end, |(_, cut)| cut);
            if cut >= end {
                break;
            }
            rows.push(start..cut);
            (start, far) = (cut, cut);
        }
        far = end;
    }
    rows.push(start..line.len());
    rows
}

/// Text from elsewhere with every way of ending a line made the field's own.
pub(super) fn own_lines(text: &str) -> String {
    text.replace("\r\n", "\n")
        .replace(['\r', '\u{85}', '\u{2028}', '\u{2029}'], "\n")
}

/// The row the caret at `offset` stands in. Where a line of the text wraps, the offset that ends
/// one row starts the next; the caret stands in the upper one only when `upstream`.
pub(super) fn row_of(rows: &[Row], offset: usize, upstream: bool) -> usize {
    let row = rows
        .partition_point(|row| row.range.start <= offset)
        .saturating_sub(1);
    match row.checked_sub(1) {
        Some(above) if upstream && rows[above].wraps && rows[above].range.end == offset => above,
        _ => row,
    }
}

/// The offset in a row's text whose place is nearest to `target`.
pub(super) fn closest(row: &str, target: f32, x: impl Fn(usize) -> f32) -> usize {
    row.grapheme_indices(true)
        .map(|(at, _)| at)
        .chain([row.len()])
        .min_by(|&a, &b| (x(a) - target).abs().total_cmp(&(x(b) - target).abs()))
        .unwrap_or(0)
}

/// What of a row a selection covers, from one place to another, in a field `width` wide. A
/// selection that goes on past the row is drawn to the field's edge. `x` says where each byte of
/// the row's own text stands.
pub(super) fn highlight(
    row: &Row,
    selection: &Range<usize>,
    length: usize,
    width: f32,
    x: impl Fn(usize) -> f32,
) -> Option<(f32, f32)> {
    let Range { start, end } = row.range;
    // A row that ends a line of the text holds its newline too.
    let held = if row.wraps || end == length {
        end
    } else {
        end + 1
    };
    if selection.is_empty() || selection.start >= held || selection.end <= start {
        return None;
    }
    let from = x(selection.start.clamp(start, end) - start);
    let to = if selection.end > end {
        width
    } else {
        x(selection.end - start)
    };
    Some((from.min(width), to.clamp(from.min(width), width)))
}

/// Where the word before `offset` starts.
pub(super) fn word_before(text: &str, offset: usize) -> usize {
    text[..offset]
        .unicode_word_indices()
        .next_back()
        .map_or(0, |(at, _)| at)
}

/// Where the word after `offset` ends.
pub(super) fn word_after(text: &str, offset: usize) -> usize {
    text[offset..]
        .unicode_word_indices()
        .next()
        .map_or(text.len(), |(at, word)| offset + at + word.len())
}

/// What a second press on the letter at `offset` selects: the word it is of, or what parts that
/// from the next. Past the last letter of the text, it is that letter's.
pub(super) fn word_at(text: &str, offset: usize) -> Range<usize> {
    let offset = if offset < text.len() {
        offset
    } else {
        text.grapheme_indices(true)
            .next_back()
            .map_or(0, |(at, _)| at)
    };
    text.split_word_bound_indices()
        .map(|(at, part)| at..at + part.len())
        .find(|part| part.contains(&offset))
        .unwrap_or(offset..offset)
}

/// What a third press there selects: the line of the text, with the newline that ends it.
pub(super) fn line_at(text: &str, offset: usize) -> Range<usize> {
    paragraph_start(text, offset)..next_paragraph(text, offset)
}

/// Where the line of the text after the one that holds `offset` starts, or where the text ends.
pub(super) fn next_paragraph(text: &str, offset: usize) -> usize {
    (paragraph_end(text, offset) + 1).min(text.len())
}

/// Where the letter of a row's text that lies under a place across it starts, or none past the
/// row's end.
pub(super) fn under(row: &str, target: f32, x: impl Fn(usize) -> f32) -> Option<usize> {
    if target >= x(row.len()) {
        return None;
    }
    let before = row
        .grapheme_indices(true)
        .map(|(at, _)| at)
        .take_while(|&at| x(at) <= target)
        .last();
    Some(before.unwrap_or(0))
}

/// The start of the line of the text that holds `offset`: its paragraph, which may take many
/// rows.
pub(super) fn paragraph_start(text: &str, offset: usize) -> usize {
    text[..offset].rfind('\n').map_or(0, |at| at + 1)
}

/// The end of that paragraph, before its newline.
pub(super) fn paragraph_end(text: &str, offset: usize) -> usize {
    text[offset..]
        .find('\n')
        .map_or(text.len(), |at| offset + at)
}

/// How tall the field stands with this many rows: from one line to `most`; past that it scrolls.
pub(super) fn height(rows: usize, most: usize, line: f32) -> f32 {
    rows.clamp(1, most.max(1)) as f32 * line
}

/// How far the field is scrolled once `row` is brought into a view this tall, moving no more
/// than it has to.
pub(super) fn reveal(scroll: f32, row: usize, line: f32, view: f32) -> f32 {
    let top = row as f32 * line;
    scroll.max(top + line - view).min(top)
}

/// The scroll kept between the first row and the last.
pub(super) fn limit(scroll: f32, rows: usize, line: f32, view: f32) -> f32 {
    scroll.clamp(0., (rows as f32 * line - view).max(0.))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line laid out with every letter ten wide.
    fn even(line: &str) -> impl Fn(usize) -> f32 + '_ {
        |at| line[..at].chars().count() as f32 * 10.
    }

    fn broken(line: &str, width: f32) -> Vec<&str> {
        wrap(line, width, even(line))
            .into_iter()
            .map(|row| &line[row])
            .collect()
    }

    /// "hello world" broken after its space, and "x" on a line of its own.
    fn three_rows() -> [Row; 3] {
        [(0..6, true), (6..11, false), (12..13, false)].map(|(range, wraps)| Row { range, wraps })
    }

    #[test]
    fn rows_break_after_spaces_which_hang_past_the_edge() {
        assert_eq!(broken("", 50.), [""]);
        assert_eq!(broken("hello", 50.), ["hello"]);
        assert_eq!(broken("hello world", 50.), ["hello ", "world"]);
        assert_eq!(broken("hello     ", 50.), ["hello     "]);
        assert_eq!(broken("one two three", 80.), ["one two ", "three"]);
    }

    #[test]
    fn rows_break_where_the_system_breaks_them() {
        // Korean parts between its syllables, and an address after its slashes.
        assert_eq!(
            broken("모든 탭을 살펴보고", 70.),
            ["모든 탭을 살", "펴보고"]
        );
        assert_eq!(
            broken("go example.com/docs/page", 160.),
            ["go example.com/", "docs/page"]
        );
    }

    #[test]
    fn a_word_wider_than_the_field_is_broken_where_it_runs_over() {
        assert_eq!(broken("aaaaaaaa", 30.), ["aaa", "aaa", "aa"]);
        assert_eq!(broken("go aaaaaaa", 40.), ["go ", "aaaa", "aaa"]);
        assert_eq!(broken("ab", 5.), ["a", "b"]);
    }

    #[test]
    fn the_caret_stands_below_a_wrap_unless_it_came_from_above() {
        let rows = three_rows();
        assert_eq!(row_of(&rows, 0, false), 0);
        assert_eq!(row_of(&rows, 6, false), 1);
        assert_eq!(row_of(&rows, 6, true), 0);
        assert_eq!(row_of(&rows, 11, true), 1);
        assert_eq!(row_of(&rows, 12, true), 2);
        assert_eq!(row_of(&rows, 13, false), 2);
    }

    #[test]
    fn a_place_across_a_row_finds_the_nearest_offset() {
        let x = even("abc");
        assert_eq!(closest("abc", -5., &x), 0);
        assert_eq!(closest("abc", 14., &x), 1);
        assert_eq!(closest("abc", 16., &x), 2);
        assert_eq!(closest("abc", 100., &x), 3);
    }

    #[test]
    fn a_place_across_a_row_lies_on_one_letter_or_past_them_all() {
        let x = even("abc");
        assert_eq!(under("abc", -5., &x), Some(0));
        assert_eq!(under("abc", 19., &x), Some(1));
        assert_eq!(under("abc", 29., &x), Some(2));
        assert_eq!(under("abc", 30., &x), None);
        assert_eq!(under("", 0., even("")), None);
    }

    #[test]
    fn a_selection_runs_to_the_edge_of_the_rows_it_passes() {
        let rows = three_rows();
        let drawn = |selection: Range<usize>| {
            rows.each_ref()
                .map(|row| highlight(row, &selection, 13, 100., |at| at as f32 * 10.))
        };
        assert_eq!(
            drawn(0..13),
            [Some((0., 100.)), Some((0., 100.)), Some((0., 10.))]
        );
        assert_eq!(drawn(6..8), [None, Some((0., 20.)), None]);
        // The newline alone.
        assert_eq!(drawn(11..12), [None, Some((50., 100.)), None]);
        assert_eq!(drawn(3..3), [None, None, None]);
    }

    #[test]
    fn words_and_lines_of_the_text() {
        let text = "Open the docs\n요약해 줘";
        assert_eq!(word_before(text, text.len()), text.len() - "줘".len());
        assert_eq!(word_before(text, 11), 9);
        assert_eq!(word_after(text, 0), 4);
        assert_eq!(word_after(text, 4), 8);
        assert_eq!(word_after(text, text.len()), text.len());
        assert_eq!(&text[word_at(text, 6)], "the");
        // Past the end of a line it is the newline, and past the end of the text its last word.
        assert_eq!(word_at(text, 13), 13..14);
        assert_eq!(&text[word_at(text, text.len())], "줘");
        assert_eq!(word_at("one two\n", 8), 7..8);
        assert_eq!(word_at("", 0), 0..0);
        assert_eq!(&text[line_at(text, 2)], "Open the docs\n");
        assert_eq!(&text[line_at(text, 13)], "Open the docs\n");
        assert_eq!(&text[line_at(text, 17)], "요약해 줘");
        assert_eq!(paragraph_start(text, 17), 14);
        assert_eq!(paragraph_end(text, 2), 13);
        assert_eq!(paragraph_end(text, 17), text.len());
    }

    #[test]
    fn the_field_grows_to_its_most_rows_and_then_scrolls() {
        assert_eq!(height(0, 8, 17.), 17.);
        assert_eq!(height(3, 8, 17.), 51.);
        assert_eq!(height(20, 8, 17.), 136.);
        // The tenth row is brought up from below, and the second down from above.
        assert_eq!(reveal(0., 9, 17., 136.), 34.);
        assert_eq!(reveal(51., 1, 17., 136.), 17.);
        assert_eq!(reveal(17., 5, 17., 136.), 17.);
        assert_eq!(limit(100., 10, 17., 136.), 34.);
        assert_eq!(limit(5., 3, 17., 51.), 0.);
    }

    #[test]
    fn every_way_of_ending_a_line_becomes_the_same_one() {
        assert_eq!(own_lines("a\r\nb\rc\u{2028}d\ne"), "a\nb\nc\nd\ne");
    }
}
