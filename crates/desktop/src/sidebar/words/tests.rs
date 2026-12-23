use std::cell::RefCell;

use gpui::{AnyElement, Modifiers, MouseButton, Render, TestAppContext, point, px};

use super::*;

/// A view that draws what a test gives it.
struct Harness(Box<dyn Fn() -> AnyElement>);

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        (self.0)()
    }
}

fn spot(block: usize, offset: usize) -> Spot {
    Spot { block, offset }
}

fn drag(from: Spot, to: Spot) -> Selection {
    Selection {
        anchor: from,
        head: to,
    }
}

#[test]
fn a_selection_takes_in_the_part_of_each_block_it_runs_over() {
    let selection = drag(spot(1, 2), spot(3, 4));
    assert_eq!(selection.within(0, 10), None, "before it");
    assert_eq!(selection.within(1, 10), Some(2..10), "from where it begins");
    assert_eq!(
        selection.within(2, 7),
        Some(0..7),
        "all of what lies between"
    );
    assert_eq!(selection.within(3, 10), Some(0..4), "to where it ends");
    assert_eq!(selection.within(4, 10), None, "after it");
    // Inside one block it is the span between the two places.
    assert_eq!(drag(spot(0, 3), spot(0, 8)).within(0, 10), Some(3..8));
    // A short block does not let the selection run past its end.
    assert_eq!(drag(spot(0, 3), spot(0, 50)).within(0, 10), Some(3..10));
    // Nothing between two places that are one.
    assert_eq!(drag(spot(2, 5), spot(2, 5)).within(2, 10), None);
}

#[test]
fn a_drag_back_over_the_words_selects_the_same_words_as_one_forward() {
    let forward = drag(spot(0, 2), spot(2, 3));
    let backward = drag(spot(2, 3), spot(0, 2));
    for (index, len) in [(0, 6), (1, 4), (2, 9)] {
        assert_eq!(forward.within(index, len), backward.within(index, len));
    }
    let blocks = ["hello world", "second", "third line"];
    assert_eq!(extract(&blocks, forward), extract(&blocks, backward));
}

#[test]
fn copying_gives_the_words_with_a_line_break_where_a_block_ends() {
    let blocks = ["hello world", "second", "third line"];
    assert_eq!(
        extract(&blocks, drag(spot(0, 6), spot(0, 11))).as_deref(),
        Some("world")
    );
    assert_eq!(
        extract(&blocks, drag(spot(0, 6), spot(2, 5))).as_deref(),
        Some("world\nsecond\nthird")
    );
    // From the very start to the very end is every word.
    assert_eq!(
        extract(&blocks, drag(spot(0, 0), spot(2, 10))).as_deref(),
        Some("hello world\nsecond\nthird line")
    );
    // Nothing selected copies nothing, and a selection past the words is held to them.
    assert_eq!(extract(&blocks, drag(spot(1, 3), spot(1, 3))), None);
    assert_eq!(extract(&blocks, drag(spot(5, 0), spot(6, 0))), None);
    assert_eq!(
        extract(&blocks, drag(spot(2, 6), spot(9, 9))).as_deref(),
        Some("line")
    );
}

#[test]
fn words_in_other_scripts_are_cut_between_letters() {
    // Each Korean letter is three bytes.
    let blocks = ["안녕하세요", "탭 검색"];
    assert_eq!(
        extract(&blocks, drag(spot(0, 3), spot(0, 9))).as_deref(),
        Some("녕하")
    );
    assert_eq!(
        extract(&blocks, drag(spot(0, 9), spot(1, 3))).as_deref(),
        Some("세요\n탭")
    );
    // A place in the middle of a letter takes nothing from that block rather than breaking it.
    assert_eq!(extract(&blocks, drag(spot(0, 4), spot(0, 9))), None);
}

/// Two blocks of words, drawn in a window of the test platform.
fn drawn(words: &Words, app: &mut TestAppContext) -> Vec<Bounds<Pixels>> {
    let words = words.clone();
    let (_, cx) = app.add_window_view({
        let words = words.clone();
        move |_, _| {
            Harness(Box::new(move || {
                words.begin();
                div()
                    .w(px(300.))
                    .flex()
                    .flex_col()
                    .child(words.text("hello world"))
                    .child(words.text("second"))
                    .into_any_element()
            }))
        }
    });
    cx.run_until_parked();
    let shown = words
        .state
        .blocks
        .borrow()
        .iter()
        .filter_map(|block| block.shown.get())
        .collect();
    shown
}

#[test]
fn words_are_found_by_where_they_were_drawn_and_never_before() {
    let mut app = TestAppContext::single();
    let words = app.update(Words::new);
    // Before anything is drawn there is nowhere on the words to be, and nothing to ask.
    assert_eq!(words.spot(point(px(10.), px(10.))), None);
    assert_eq!(words.nearest(point(px(10.), px(10.))), None);
    let shown = drawn(&words, &mut app);
    assert_eq!(shown.len(), 2, "both blocks drew, and said where");
    let (first, second) = (shown[0], shown[1]);
    assert!(second.top() >= first.bottom(), "one under the other");
    let on_first = first.center();
    assert_eq!(words.spot(on_first).map(|spot| spot.block), Some(0));
    assert_eq!(words.spot(second.center()).map(|spot| spot.block), Some(1));
    // Off the side of the words, and under them, is not on them.
    assert_eq!(
        words.spot(point(first.right() + px(50.), first.center().y)),
        None
    );
    // But a drag that has gone off them still has a place: above them is their start,
    // below them their end.
    assert_eq!(
        words.nearest(point(px(5.), first.top() - px(10.))),
        Some(spot(0, 0))
    );
    assert_eq!(
        words.nearest(point(px(5.), second.bottom() + px(10.))),
        Some(spot(1, "second".len()))
    );
}

#[test]
fn a_drag_over_the_words_selects_them_and_a_click_selects_nothing() {
    let mut app = TestAppContext::single();
    let words = app.update(Words::new);
    let shown = drawn(&words, &mut app);
    let (first, second) = (shown[0], shown[1]);
    // A press on the words begins a selection; nothing is drawn selected yet.
    assert_eq!(words.press(first.center(), 1, true), (true, false));
    // The drag takes it down into the next block, and it is drawn selected.
    assert!(words.drag(second.center()));
    words.release();
    let copied = words
        .selected()
        .expect("a drag over two blocks selects words");
    assert!(
        copied.contains('\n'),
        "the blocks are told apart: {copied:?}"
    );
    // A press that is released where it was is a click, and selects nothing. The selection
    // before it was on screen, so a press says that something changed.
    assert_eq!(words.press(first.center(), 1, true), (true, true));
    words.release();
    assert_eq!(words.selected(), None);
    // A press off the words is not on them.
    assert_eq!(
        words
            .press(point(first.right() + px(50.), first.center().y), 1, false)
            .0,
        false
    );
    // One beside them, where nothing else takes it, begins at the words nearest it.
    let beside = point(px(5.), first.top() - px(10.));
    assert_eq!(words.press(beside, 1, true), (true, false));
    assert!(words.drag(point(px(5.), second.bottom() + px(10.))));
    words.release();
    assert_eq!(words.selected().as_deref(), Some("hello world\nsecond"));
    // Let go of where it was, it leaves nothing selected, however often it is pressed.
    words.press(beside, 3, true);
    words.release();
    assert_eq!(words.selected(), None);
    // Everything can be selected at once.
    words.select_all();
    assert_eq!(words.selected().as_deref(), Some("hello world\nsecond"));
}

#[test]
fn a_second_press_takes_the_word_and_a_third_the_block() {
    let mut app = TestAppContext::single();
    let words = app.update(Words::new);
    let shown = drawn(&words, &mut app);
    let first = shown[0];
    // The first block is "hello world". Which word a place falls in depends on the letters' widths,
    // which the test platform's text system does not give; that a word is taken, and not the whole
    // block, is what is known here (`word_range` is tested by its offsets).
    let at = point(first.left() + px(2.), first.center().y);
    assert_eq!(words.press(at, 2, true), (true, false));
    words.release();
    let word = words.selected().expect("a second press takes a word");
    assert!(
        ["hello", " ", "world"].contains(&word.as_str()),
        "one piece of the block: {word:?}"
    );
    assert_eq!(words.press(at, 3, true), (true, true));
    words.release();
    assert_eq!(words.selected().as_deref(), Some("hello world"));
    // A press by itself starts over from nothing.
    assert_eq!(words.press(at, 1, true), (true, true));
    words.release();
    assert_eq!(words.selected(), None);
}

#[test]
fn the_word_under_a_place_is_found_between_the_spaces_and_marks_around_it() {
    let line = "Open the docs, then 안녕하세요 world";
    let word = |offset| &line[word_range(line, offset)];
    assert_eq!(word(0), "Open");
    assert_eq!(word(3), "Open");
    assert_eq!(word(4), " ", "a space is the run of spaces it is in");
    assert_eq!(word(5), "the");
    assert_eq!(word(13), ",");
    let korean = line.find('안').unwrap();
    assert_eq!(word(korean), "안녕하세요");
    assert_eq!(
        word(korean + 3),
        "안녕하세요",
        "the middle of a Korean word"
    );
    // At the end, and past it, the last piece: the end of a line is a place to press.
    assert_eq!(word(line.len()), "world");
    assert_eq!(word(line.len() + 9), "world");
    assert_eq!(word_range("", 0), 0..0);
}

#[test]
fn an_answer_in_markdown_is_drawn_without_its_marks_and_copied_as_it_reads() {
    let mut app = TestAppContext::single();
    let words = app.update(Words::new);
    let opened: Rc<RefCell<Vec<String>>> = Rc::default();
    let (_, cx) = app.add_window_view({
        let (words, opened) = (words.clone(), opened.clone());
        move |_, _| {
            Harness(Box::new(move || {
                words.begin();
                let opened = opened.clone();
                let open: agent_home::markdown::Open =
                    Rc::new(move |address, _, _| opened.borrow_mut().push(address.to_owned()));
                div()
                    .w(px(300.))
                    .child(words.answer(
                        "Found two:\n\n- **AULA F75**: *$66.99*\n- `Kisnt` [KN85](https://example.com)",
                        crate::lively::LIGHT,
                        open,
                    ))
                    .into_any_element()
            }))
        }
    });
    cx.run_until_parked();
    // A block for the paragraph and one for each item, each drawn where it can be selected.
    assert_eq!(words.state.blocks.borrow().len(), 3);
    // The middle of a letter of the last item: of "Kisnt", or of its link "KN85".
    let letter = |at: usize| {
        let blocks = words.state.blocks.borrow();
        let item = &blocks[2];
        let from = item.layout.position_for_index(at).expect("drawn");
        let to = item.layout.position_for_index(at + 1).expect("drawn");
        point(
            (from.x + to.x) / 2.,
            from.y + item.layout.line_height() / 2.,
        )
    };
    let link = "Kisnt ".len();
    // A click on the link opens it; one beside it does not.
    cx.simulate_click(letter(link), Modifiers::none());
    assert_eq!(*opened.borrow(), ["https://example.com"]);
    cx.simulate_click(letter(1), Modifiers::none());
    assert_eq!(opened.borrow().len(), 1);
    // A press that moves over the link's words selects them, and opens nothing.
    cx.simulate_mouse_down(letter(link), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(letter(link + 3), MouseButton::Left, Modifiers::none());
    assert_eq!(opened.borrow().len(), 1);
    words.select_all();
    assert_eq!(
        words.selected().as_deref(),
        Some("Found two:\nAULA F75: $66.99\nKisnt KN85")
    );
}
