//! The words of the conversation in the Agent panel, which can be selected by dragging across
//! them, and copied.
//!
//! gpui draws text but has no selection of its own. Each block of words (a message, a line of an
//! answer) is laid out as [`StyledText`], with the part that is selected marked, and says where it
//! was drawn. A selection runs from a place in one block to a place in another, over as many
//! blocks as lie between, and copying it gives those words with a line break where a block ends.

use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
};

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Div, FocusHandle, HighlightStyle,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, SharedString, StyledText,
    TextLayout, Window, actions, canvas, div, prelude::*, rgba,
};

use crate::{lively::ACCENT, window::BrowserWindow};

actions!(sid_words, [CopyWords, SelectAllWords]);

/// A place in the words: which block, and how far into its text, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Spot {
    block: usize,
    offset: usize,
}

/// Where a drag began and where it is now, which may be before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Selection {
    anchor: Spot,
    head: Spot,
}

impl Selection {
    /// The two ends, the earlier first.
    fn ordered(self) -> (Spot, Spot) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    /// The part of block `index`, `len` bytes long, that the selection takes in.
    fn within(self, index: usize, len: usize) -> Option<Range<usize>> {
        let (start, end) = self.ordered();
        if index < start.block || index > end.block {
            return None;
        }
        let from = if index == start.block {
            start.offset
        } else {
            0
        };
        let to = if index == end.block { end.offset } else { len };
        let (from, to) = (from.min(len), to.min(len));
        (from < to).then_some(from..to)
    }
}

/// The words a selection takes in, with a line break where a block ends. None when it takes none.
fn extract(blocks: &[&str], selection: Selection) -> Option<String> {
    let (start, end) = selection.ordered();
    if start == end || start.block >= blocks.len() {
        return None;
    }
    let last = end.block.min(blocks.len() - 1);
    let taken: Vec<&str> = (start.block..=last)
        .map(|block| {
            let text = blocks[block];
            let from = if block == start.block {
                start.offset
            } else {
                0
            };
            let to = if block == end.block {
                end.offset
            } else {
                text.len()
            };
            let (from, to) = (from.min(text.len()), to.min(text.len()));
            // `get` is None where a place is not at the edge of a letter, and nothing is taken.
            text.get(from..to.max(from)).unwrap_or("")
        })
        .collect();
    let words = taken.join("\n");
    (!words.is_empty()).then_some(words)
}

/// One block of words, as the last frame drew it.
struct Block {
    layout: TextLayout,
    text: SharedString,
    /// Where it was drawn. Not before it has been: the layout cannot be asked before that.
    shown: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Block {
    /// How far into the text `at` is: the nearest edge of a letter.
    fn offset(&self, at: Point<Pixels>) -> Option<usize> {
        self.shown.get()?;
        let (Ok(offset) | Err(offset)) = self.layout.index_for_position(at);
        Some(offset.min(self.text.len()))
    }
}

#[derive(Default)]
struct State {
    /// The blocks of the frame, top to bottom.
    blocks: RefCell<Vec<Block>>,
    selection: Cell<Option<Selection>>,
    dragging: Cell<bool>,
}

/// The words of the conversation.
#[derive(Clone)]
pub(crate) struct Words {
    state: Rc<State>,
    /// What has the keyboard once a press has been on the words, so that a copy goes to them.
    focus: FocusHandle,
}

impl Words {
    pub(crate) fn new(cx: &mut App) -> Self {
        Self {
            state: Rc::default(),
            focus: cx.focus_handle(),
        }
    }

    pub(crate) fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    /// A frame begins: the blocks are drawn again, and each says where it is.
    pub(crate) fn begin(&self) {
        self.state.blocks.borrow_mut().clear();
    }

    /// Nothing is selected.
    pub(crate) fn clear(&self) {
        self.state.selection.set(None);
        self.state.dragging.set(false);
    }

    /// A block of words, drawn so that it can be selected. It takes the text style of what holds
    /// it.
    pub(crate) fn text(&self, text: impl Into<SharedString>) -> Div {
        let text: SharedString = text.into();
        let index = self.state.blocks.borrow().len();
        let marked = self
            .state
            .selection
            .get()
            .and_then(|selection| selection.within(index, text.len()))
            // A selection left from other words may not fall between letters of these.
            .filter(|range| text.is_char_boundary(range.start) && text.is_char_boundary(range.end));
        let styled = StyledText::new(text.clone()).with_highlights(marked.map(|range| {
            (
                range,
                HighlightStyle {
                    background_color: Some(rgba((ACCENT << 8) | 0x40).into()),
                    ..Default::default()
                },
            )
        }));
        let shown = Rc::new(Cell::new(None));
        self.state.blocks.borrow_mut().push(Block {
            layout: styled.layout().clone(),
            text,
            shown: shown.clone(),
        });
        div()
            .relative()
            .cursor(CursorStyle::IBeam)
            .child(styled)
            .child(
                // After the words, so that when this says where it is, their layout is done.
                canvas(move |bounds, _, _| shown.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
    }

    /// The place on the words that `at` is over, if it is over any.
    fn spot(&self, at: Point<Pixels>) -> Option<Spot> {
        let blocks = self.state.blocks.borrow();
        blocks.iter().enumerate().find_map(|(block, words)| {
            let bounds = words.shown.get()?;
            if !bounds.contains(&at) {
                return None;
            }
            Some(Spot {
                block,
                offset: words.offset(at)?,
            })
        })
    }

    /// The place nearest `at`, for a drag that has gone off the words: above them is where they
    /// begin, below them where they end, and between two blocks the one that is level with it.
    fn nearest(&self, at: Point<Pixels>) -> Option<Spot> {
        let blocks = self.state.blocks.borrow();
        let shown: Vec<(usize, Bounds<Pixels>)> = blocks
            .iter()
            .enumerate()
            .filter_map(|(index, words)| Some((index, words.shown.get()?)))
            .collect();
        let (first, last) = (shown.first()?, shown.last()?);
        if at.y < first.1.top() {
            return Some(Spot {
                block: first.0,
                offset: 0,
            });
        }
        if at.y >= last.1.bottom() {
            return Some(Spot {
                block: last.0,
                offset: blocks[last.0].text.len(),
            });
        }
        let &(index, bounds) = shown.iter().find(|(_, bounds)| at.y < bounds.bottom())?;
        if at.y < bounds.top() {
            // In the gap above a block: where it begins.
            return Some(Spot {
                block: index,
                offset: 0,
            });
        }
        Some(Spot {
            block: index,
            offset: blocks[index].offset(at)?,
        })
    }

    /// A press at `at`. A selection begins if it is on the words, and is dropped if it is not.
    /// The answer is whether it is on the words, and whether what is drawn has changed.
    pub(crate) fn press(&self, at: Point<Pixels>) -> (bool, bool) {
        let before = self.state.selection.get();
        let spot = self.spot(at);
        self.state.dragging.set(spot.is_some());
        self.state.selection.set(spot.map(|spot| Selection {
            anchor: spot,
            head: spot,
        }));
        (
            spot.is_some(),
            before.is_some_and(|before| before.anchor != before.head),
        )
    }

    /// The pointer is at `at` with the button down. Whether what is drawn has changed.
    pub(crate) fn drag(&self, at: Point<Pixels>) -> bool {
        if !self.state.dragging.get() {
            return false;
        }
        let (Some(head), Some(selection)) = (self.nearest(at), self.state.selection.get()) else {
            return false;
        };
        if selection.head == head {
            return false;
        }
        self.state
            .selection
            .set(Some(Selection { head, ..selection }));
        true
    }

    /// The button is up. A press that went nowhere was a click, and selects nothing.
    pub(crate) fn release(&self) {
        self.state.dragging.set(false);
        if self
            .state
            .selection
            .get()
            .is_some_and(|selection| selection.anchor == selection.head)
        {
            self.state.selection.set(None);
        }
    }

    /// All the words are selected.
    pub(crate) fn select_all(&self) {
        let blocks = self.state.blocks.borrow();
        let Some(last) = blocks.len().checked_sub(1) else {
            return;
        };
        self.state.selection.set(Some(Selection {
            anchor: Spot {
                block: 0,
                offset: 0,
            },
            head: Spot {
                block: last,
                offset: blocks[last].text.len(),
            },
        }));
    }

    /// The words that are selected, if any are.
    fn selected(&self) -> Option<String> {
        let selection = self.state.selection.get()?;
        let blocks = self.state.blocks.borrow();
        let texts: Vec<&str> = blocks.iter().map(|words| words.text.as_ref()).collect();
        extract(&texts, selection)
    }

    /// Puts the selected words on the clipboard.
    pub(crate) fn copy(&self, cx: &mut App) {
        if let Some(words) = self.selected() {
            cx.write_to_clipboard(ClipboardItem::new_string(words));
        }
    }
}

impl BrowserWindow {
    /// A press on the conversation. When it is on the words the keyboard goes to them, so that a
    /// copy finds them, and a selection begins; elsewhere in it, a button's or a field's own press
    /// is left alone.
    pub(crate) fn press_words(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (on_words, changed) = self.sidebar.words.press(event.position);
        if on_words {
            window.focus(self.sidebar.words.focus());
            self.engine.focus(false);
        }
        if on_words || changed {
            cx.notify();
        }
    }

    pub(crate) fn drag_words(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if event.pressed_button != Some(MouseButton::Left) {
            self.sidebar.words.release();
        } else if self.sidebar.words.drag(event.position) {
            cx.notify();
        }
    }

    pub(crate) fn release_words(&mut self) {
        self.sidebar.words.release();
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AnyElement, Render, TestAppContext, point, px};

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
        assert_eq!(words.press(first.center()), (true, false));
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
        assert_eq!(words.press(first.center()), (true, true));
        words.release();
        assert_eq!(words.selected(), None);
        // A press off the words is not on them.
        assert_eq!(
            words
                .press(point(first.right() + px(50.), first.center().y))
                .0,
            false
        );
        // Everything can be selected at once.
        words.select_all();
        assert_eq!(words.selected().as_deref(), Some("hello world\nsecond"));
    }
}
