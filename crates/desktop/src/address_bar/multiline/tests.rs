use gpui::{AppContext as _, TestAppContext};

use super::*;

// As the text view of the original composer selects in this line:
// Open 0..4, the 5..8, docs 9..13, page 14..18, and 19..22, read 23..27, it 28..30.
const LINE: &str = "Open the docs page and read it";

fn word(offset: usize) -> Range<usize> {
    rows::word_at(LINE, offset)
}

/// The selection as a press with Shift on `at` leaves it, and as each drag from there does.
fn shift_by_words(selected: Range<usize>, at: usize, drags: &[usize]) -> Vec<Range<usize>> {
    let grab = Grab::shifted(Unit::Word, LINE, &selected, at, &word(at));
    let pressed = grab.reaching(&word(at)).0;
    std::iter::once(pressed)
        .chain(drags.iter().map(|&to| grab.reaching(&word(to)).0))
        .collect()
}

fn shift_by_letters(selected: Range<usize>, at: usize, drags: &[usize]) -> Vec<Range<usize>> {
    let grab = Grab::shifted(Unit::Letter, LINE, &selected, at, &(at..at));
    std::iter::once(grab.reaching(&(at..at)).0)
        .chain(drags.iter().map(|&to| grab.reaching(&(to..to)).0))
        .collect()
}

#[test]
fn a_drag_takes_from_what_was_pressed_on_to_what_it_reaches() {
    let grab = Grab {
        unit: Unit::Word,
        reach: Reach::From(word(10)),
    };
    assert_eq!(grab.reaching(&word(25)), (9..27, false));
    assert_eq!(grab.reaching(&word(6)), (5..13, true));
    assert_eq!(grab.reaching(&word(13)), (9..14, false));
}

#[test]
fn a_press_with_shift_moves_the_nearer_end() {
    let words = |selected, at| shift_by_words(selected, at, &[]).remove(0);
    assert_eq!(words(9..27, 1), 0..27);
    assert_eq!(words(9..27, 29), 9..30);
    assert_eq!(words(9..27, 15), 14..27);
    assert_eq!(words(0..30, 15), 14..30);
    assert_eq!(words(0..30, 16), 0..18);
    let letters = |selected, at| shift_by_letters(selected, at, &[]).remove(0);
    // Half way between the two, it is the start.
    assert_eq!(letters(9..13, 11), 11..13);
    assert_eq!(letters(9..13, 12), 9..12);
    // With only a caret, the selection runs from it.
    assert_eq!(letters(12..12, 25), 12..25);
    assert_eq!(letters(12..12, 1), 1..12);
}

#[test]
fn the_end_a_press_with_shift_moved_goes_on_with_the_pointer() {
    assert_eq!(shift_by_words(9..27, 1, &[29, 15]), [0..27, 0..30, 14..27]);
    assert_eq!(shift_by_words(9..27, 29, &[20, 1]), [9..30, 9..22, 0..30]);
    assert_eq!(shift_by_words(9..27, 15, &[29]), [14..27, 14..30]);
    assert_eq!(
        shift_by_letters(9..18, 1, &[25, 12, 18]),
        [1..18, 1..25, 12..18, 18..18]
    );
    assert_eq!(shift_by_letters(9..18, 16, &[3, 25]), [9..16, 3..16, 9..25]);
}

#[test]
fn the_nearer_end_is_counted_in_letters_not_in_bytes() {
    let text = "가나다라 abcdefg";
    let whole = 0..text.len();
    let pressed = |at| {
        Grab::shifted(Unit::Letter, text, &whole, at, &(at..at))
            .reaching(&(at..at))
            .0
    };
    // Five letters of twelve lie before the "a", though most of the bytes do.
    let (a, e) = (text.find('a').unwrap(), text.find('e').unwrap());
    assert_eq!(pressed(a), a..text.len());
    assert_eq!(pressed(e), 0..e);
}

#[test]
fn an_empty_field_says_what_it_is_asked_to_and_its_placeholder_until_then() {
    let app = TestAppContext::single();
    let ink = Hsla {
        h: 0.5,
        s: 0.5,
        l: 0.5,
        a: 1.,
    };
    let color = Hsla { l: 0.2, ..ink };
    let field = |cx: &mut Context<AddressBar>| {
        AddressBar::with_placeholder(cx, "", "Search")
            .placeholder_strength(0.4)
            .multiline(8)
    };
    app.update(|cx| cx.new(field)).read_with(&app, |field, _| {
        let faint = Hsla { a: 0.4, ..ink };
        assert_eq!(field.empty_words(ink), ("Search".into(), faint));
        for words in ["Give a task", "Type an answer"] {
            field.ask_for(words, color);
            assert_eq!(field.empty_words(ink), (words.into(), color));
        }
    });
}
