//! Words cut to two lines, with an ellipsis where they stop, as a page cuts them (CSS's `line-clamp`).
//!
//! GPUI's own `line_clamp` does not do it. Asked for an ellipsis too, it cuts words to a single line; without one the
//! last line stops in the middle of a letter; and it keeps the lines it made of a text without how many they were cut
//! to, so that words once cut stay cut when they are to be whole. So all of the words are laid out here, what is under
//! the second line is hidden, and the ellipsis is drawn over the end of that line.

use gpui::{
    Bounds, Div, Pixels, Rgba, ShapedLine, SharedString, Window, WrapBoundary, canvas, fill, point,
    prelude::*, px, size,
};

const LINES: usize = 2;
const ELLIPSIS: &str = "…";

/// `words`, which say `text`, cut to two lines of the height `line` over a ground of this colour.
pub(super) fn cut(words: Div, text: &str, line: Pixels, ground: Rgba) -> Div {
    let text = SharedString::from(text.to_owned());
    let sign = canvas(
        move |bounds, window, _| end(text, bounds.size.width, window),
        move |bounds, end, window, cx| {
            let Some((at, sign)) = end else {
                return;
            };
            let from = bounds.origin + point(at, line * (LINES - 1));
            let rest = Bounds::new(from, size(bounds.right() - from.x, line));
            window.paint_quad(fill(rest, ground));
            sign.paint(from, line, window, cx).ok();
        },
    );
    words
        .relative()
        .max_h(line * LINES)
        .overflow_hidden()
        .child(sign.absolute().size_full())
}

/// How far into the last line that shows its words go, with the ellipsis that stands there. None when they all show.
fn end(text: SharedString, width: Pixels, window: &Window) -> Option<(Pixels, ShapedLine)> {
    let style = window.text_style();
    let size = style.font_size.to_pixels(window.rem_size());
    let system = window.text_system();
    let run = [style.to_run(text.len())];
    let paragraphs = system
        .shape_text(text, size, &run, Some(width), None)
        .ok()?;
    let mut rows = paragraphs
        .iter()
        .flat_map(|words| (0..=words.wrap_boundaries().len()).map(move |row| (words, row)))
        .skip(LINES - 1);
    let (words, row) = rows.next()?;
    rows.next()?;

    let run = [style.to_run(ELLIPSIS.len())];
    let sign = system.shape_line(ELLIPSIS.into(), size, &run, None);
    let breaks = words.wrap_boundaries();
    let place = |at: &WrapBoundary| words.runs()[at.run_ix].glyphs[at.glyph_ix].position.x;
    let start = row.checked_sub(1).map_or(px(0.), |at| place(&breaks[at]));
    let whole = words.unwrapped_layout.width;
    let room = (start + width - sign.width).min(breaks.get(row).map_or(whole, place));
    let letters = words.runs().iter().flat_map(|run| &run.glyphs);
    let mut letters = letters
        .skip_while(|letter| letter.position.x < start)
        .peekable();
    let mut at = start;
    while let Some(letter) = letters.next() {
        let after = letters.peek().map_or(whole, |next| next.position.x);
        if after > room {
            break;
        }
        if !words.text[letter.index..].starts_with(' ') {
            at = after;
        }
    }
    Some((at - start, sign))
}

#[cfg(test)]
mod tests {
    use gpui::{Empty, TestAppContext};

    use super::*;

    /// How many letters are left in the second of the lines of 160 px, a letter of the test window being 9.6 wide.
    fn ends(text: &str) -> Option<usize> {
        let mut app = TestAppContext::single();
        let (_, cx) = app.add_window_view(|_, _| Empty);
        cx.update(|window, _| {
            let (at, sign) = end(text.to_owned().into(), px(160.), window)?;
            assert_eq!(sign.width, px(9.6));
            Some((f32::from(at) / 9.6).round() as usize)
        })
    }

    #[test]
    fn words_that_show_whole_have_no_ellipsis() {
        assert_eq!(ends(""), None);
        assert_eq!(ends("A lamp"), None);
        assert_eq!(ends("A lamp for the\ndesk"), None);
        assert_eq!(ends("A lamp for the desk at home"), None);
    }

    /// Sixteen letters fit in a line, and the ellipsis is one of them.
    #[test]
    fn the_ellipsis_stands_right_after_the_last_letter_it_has_room_for() {
        // The words are "Compare the / desk lamps of / three shops": there is room after "of".
        assert_eq!(ends("Compare the desk lamps of three shops"), Some(13));
        // A line that is full loses its last letter, and so does a word that is longer than a line.
        assert_eq!(ends("A lamp\nof the same size\nand colour"), Some(15));
        assert_eq!(ends(&"a".repeat(60)), Some(15));
        // A line of its own is a line, with words in it or not.
        assert_eq!(ends("A lamp\nfor\nthe desk"), Some(3));
        assert_eq!(ends("A lamp\n\nfor the desk"), Some(0));
    }
}
