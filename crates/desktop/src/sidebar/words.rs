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

use agent_home::markdown;
use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Div, FocusHandle, HighlightStyle,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, SharedString, StyledText,
    TextLayout, Window, actions, canvas, div, prelude::*, rgb, rgba,
};
use unicode_segmentation::UnicodeSegmentation;

use crate::{
    lively::{ACCENT, Palette},
    window::BrowserWindow,
};

mod follow;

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

/// The word of `text` that the byte `offset` is in; between words, the run of spaces or marks that
/// it is in. What a second press selects. An offset at the end of the text is in its last piece.
fn word_range(text: &str, offset: usize) -> Range<usize> {
    let pieces = || {
        text.split_word_bound_indices()
            .map(|(start, piece)| start..start + piece.len())
    };
    pieces()
        .find(|piece| piece.contains(&offset))
        .or_else(|| pieces().next_back())
        .unwrap_or(0..0)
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
    /// The words of the frame before it, while something is selected (`follow`).
    before: RefCell<Vec<SharedString>>,
    selection: Cell<Option<Selection>>,
    dragging: Cell<bool>,
    /// The link in an answer a press began on.
    links: markdown::Links,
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

    /// A frame begins: the blocks are drawn again, and each says where it is. Once all its words were asked for,
    /// `follow` is to be asked where those that are selected are.
    pub(crate) fn begin(&self) {
        let blocks = self.state.blocks.take();
        let selected = self.state.selection.get().is_some();
        let kept = blocks.into_iter().filter(|_| selected);
        self.state
            .before
            .replace(kept.map(|block| block.text).collect());
    }

    /// Nothing is selected.
    pub(crate) fn clear(&self) {
        self.state.selection.set(None);
        self.state.dragging.set(false);
    }

    /// A block of words, drawn so that it can be selected. It takes the text style of what holds
    /// it.
    pub(crate) fn text(&self, text: impl Into<SharedString>) -> Div {
        let piece = markdown::Piece {
            text: text.into(),
            styles: Vec::new(),
            links: Vec::new(),
        };
        self.styled(piece, None)
    }

    /// What opens a link in an answer: a tab of its own.
    pub(crate) fn opener(cx: &Context<BrowserWindow>) -> markdown::Open {
        Rc::new(cx.listener(|view, address: &str, window, cx| {
            view.open_url(address.to_owned(), true, window, cx)
        }))
    }

    /// An answer as it was written, in Markdown: its lists, strong words, code and the rest drawn
    /// as they are meant, each block of its words one that can be selected. A link in it opens
    /// with `open`.
    pub(crate) fn answer(&self, text: &str, palette: Palette, open: markdown::Open) -> Div {
        // The canvas sets an answer in 14 px over 22, in the colours of its tokens.
        let tokens = design_tokens::Tokens::of(palette.dark);
        let look = markdown::Look {
            muted: tokens.ink_secondary.into(),
            link: rgb(palette.accent.unwrap_or(ACCENT)).into(),
            code: tokens.fill_chip.into(),
            rule: tokens.hairline.into(),
            size: 14.,
            line: 22.,
        };
        let mut words = |piece| self.styled(piece, Some(&open)).into_any_element();
        markdown::draw(&markdown::parse(text), &look, &mut words)
    }

    /// A block of words with parts of them set apart (`piece.styles`, which may overlap), drawn
    /// so that it can be selected; the selection is marked over them, and its links open with
    /// `open`.
    fn styled(&self, piece: markdown::Piece, open: Option<&markdown::Open>) -> Div {
        let markdown::Piece {
            text,
            styles,
            links,
        } = piece;
        let index = self.state.blocks.borrow().len();
        let marked = self
            .state
            .selection
            .get()
            .and_then(|selection| selection.within(index, text.len()))
            // A selection left from other words may not fall between letters of these.
            .filter(|range| text.is_char_boundary(range.start) && text.is_char_boundary(range.end));
        let mut styles = styles;
        styles.extend(marked.map(|range| {
            (
                range,
                HighlightStyle {
                    background_color: Some(rgba((ACCENT << 8) | 0x40).into()),
                    ..Default::default()
                },
            )
        }));
        let styled = StyledText::new(text.clone()).with_highlights(markdown::layered(styles));
        let shown = Rc::new(Cell::new(None));
        let layout = styled.layout().clone();
        self.state.blocks.borrow_mut().push(Block {
            layout: layout.clone(),
            text: text.clone(),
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
            .when_some(open.filter(|_| !links.is_empty()), |block, open| {
                block.child(self.state.links.over(layout, text, links, open.clone()))
            })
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

    /// A press at `at`, the `clicks`th of a run of presses. A selection begins if it is on the
    /// words, or `beside` them where nothing else takes it, at the words nearest it; else it is
    /// dropped. A second press in a row takes the word under the
    /// pointer, a third the whole block (a message, a line of an answer). The answer is whether it
    /// is on the words, and whether what is drawn has changed.
    pub(crate) fn press(&self, at: Point<Pixels>, clicks: usize, beside: bool) -> (bool, bool) {
        let before = self.state.selection.get();
        let on = self.spot(at);
        // One beside the words selects no word by itself, only what it is dragged over.
        let clicks = if on.is_some() { clicks } else { 1 };
        let spot = on.or_else(|| self.nearest(at).filter(|_| beside));
        self.state.dragging.set(spot.is_some());
        self.state.selection.set(spot.map(|spot| match clicks {
            0 | 1 => Selection {
                anchor: spot,
                head: spot,
            },
            2 => self.word_around(spot),
            _ => self.block_around(spot),
        }));
        (
            spot.is_some(),
            before.is_some_and(|before| before.anchor != before.head),
        )
    }

    /// The word of the block that `spot` is in, as a selection.
    fn word_around(&self, spot: Spot) -> Selection {
        let blocks = self.state.blocks.borrow();
        let text = blocks
            .get(spot.block)
            .map_or("", |block| block.text.as_ref());
        let word = word_range(text, spot.offset);
        Selection {
            anchor: Spot {
                block: spot.block,
                offset: word.start,
            },
            head: Spot {
                block: spot.block,
                offset: word.end,
            },
        }
    }

    /// All of the block that `spot` is in, as a selection.
    fn block_around(&self, spot: Spot) -> Selection {
        let blocks = self.state.blocks.borrow();
        let len = blocks.get(spot.block).map_or(0, |block| block.text.len());
        Selection {
            anchor: Spot {
                block: spot.block,
                offset: 0,
            },
            head: Spot {
                block: spot.block,
                offset: len,
            },
        }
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
    /// A press on the conversation. On the words, or on an empty place beside them, the keyboard goes
    /// to them, so that a copy finds them, and a selection begins; a button's or a field's own
    /// press is left alone.
    pub(crate) fn press_words(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (on_words, changed) = self.sidebar.words.press(
            event.position,
            event.click_count,
            !crate::window::drag::kept(),
        );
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
mod tests;
