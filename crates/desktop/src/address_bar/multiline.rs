//! A field of many lines, as the composer is. It grows with its text from one line to as many as
//! it is given, then scrolls, and the keys and the pointer go through it as they go through the
//! system's text view.

mod history;
mod keys;
mod layout;

pub(super) use history::Edit;
pub(crate) use keys::key_bindings;

use history::History;
use layout::{Laid, Rows, Shape};

use std::{cell::Cell, ops::Range, time::Instant};

use gpui::{
    Bounds, Context, Div, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point,
    ScrollWheelEvent, Window, point, prelude::*, px,
};

use super::{AddressBar, rows};

/// What the pointer selects by: single letters, or the words or the lines that a second and a
/// third press take.
#[derive(Clone, Copy)]
enum Unit {
    Letter,
    Word,
    Line,
}

/// How far a press reaches as it is dragged.
#[derive(Clone)]
enum Reach {
    /// From what was pressed on to what lies under the pointer.
    From(Range<usize>),
    /// A press with Shift moved one end of the selection, its start or not, and so made it `made`.
    Shifted { made: Range<usize>, start: bool },
}

/// What the pointer last took the selection by, and how a drag of that press goes on.
#[derive(Clone)]
struct Grab {
    unit: Unit,
    reach: Reach,
}

impl Grab {
    /// The selection with `there` under the pointer, and whether it is its start that goes with
    /// the pointer.
    fn reaching(&self, there: &Range<usize>) -> (Range<usize>, bool) {
        match &self.reach {
            Reach::From(first) => (
                first.start.min(there.start)..first.end.max(there.end),
                there.start < first.start,
            ),
            // The end the press moved goes on with the pointer. Dragged past the end it left, the
            // selection keeps what the press made and takes in what the pointer has reached.
            Reach::Shifted { made, start: true } if there.end <= made.end => {
                (there.start..made.end, true)
            }
            Reach::Shifted { made, start: true } => (made.start..there.end, false),
            Reach::Shifted { made, .. } if there.start >= made.start => {
                (made.start..there.end, false)
            }
            Reach::Shifted { made, .. } => (there.start..made.end, true),
        }
    }

    /// What a press with Shift on the letter or the place `at` makes of a selection, when what it
    /// takes by there is `there`.
    fn shifted(
        unit: Unit,
        text: &str,
        selected: &Range<usize>,
        at: usize,
        there: &Range<usize>,
    ) -> Self {
        // The end that moves is the nearer of the two, counted through the text as the system
        // counts it.
        let long = |from: usize, to: usize| text[from..to].encode_utf16().count();
        let start = at <= selected.start
            || at < selected.end && long(selected.start, at) <= long(at, selected.end);
        let made = if start {
            there.start..selected.end
        } else {
            selected.start..there.end
        };
        Self {
            unit,
            reach: Reach::Shifted { made, start },
        }
    }
}

/// What a field of many lines keeps besides its text.
pub(super) struct Multiline {
    /// Past this many rows the field scrolls.
    most: usize,
    /// The placeholder's color, which whoever shows the field gives it.
    faint: Cell<Option<Hsla>>,
    /// How far the rows have been scrolled up.
    scroll: f32,
    /// The caret is to be brought into view at the next paint.
    follow: bool,
    /// The place across the field the caret holds to while it goes up and down.
    column: Option<f32>,
    /// The caret stands at the end of a wrapped row, not at the start of the next.
    upstream: bool,
    /// When the field last scrolled, by which its scroller shows.
    scrolled: Option<Instant>,
    /// How the field was last painted, by which it is laid out again when a key or the pointer
    /// asks where something is.
    shape: Option<Shape>,
    /// What has been done to the text, to be taken back and done again.
    history: History,
    /// What the pointer last took the selection by. Anything else that moves the selection ends
    /// it.
    grab: Option<Grab>,
    /// The keys hold one end of the selection while they move the other. After the pointer, or
    /// anything else, they hold neither, and the way the first of them goes says which stays.
    held: bool,
}

impl Multiline {
    pub(super) fn new(most: usize) -> Self {
        Self {
            most,
            faint: Cell::new(None),
            scroll: 0.,
            follow: true,
            column: None,
            upstream: false,
            scrolled: None,
            shape: None,
            history: History::default(),
            grab: None,
            held: false,
        }
    }

    /// The caret or the selection is somewhere new, which holds to nothing of where it was.
    pub(super) fn forget(&mut self) {
        self.column = None;
        self.upstream = false;
        self.grab = None;
        self.held = false;
    }

    /// The text was given whole from elsewhere, with nothing in it to take back.
    pub(super) fn forget_changes(&mut self) {
        self.history.clear();
    }
}

impl AddressBar {
    /// The color a field of many lines draws its placeholder in. Its text and its caret take the
    /// color of the text round it.
    pub(crate) fn tint_placeholder(&self, color: Hsla) {
        if let Some(field) = &self.multiline {
            field.faint.set(Some(color));
        }
    }

    /// The field's rows for the text it holds now, broken as it was last painted.
    fn laid(&self, window: &Window) -> Option<(Laid, Shape)> {
        let shape = self.multiline.as_ref()?.shape.clone()?;
        let laid = Laid::new(window, &self.content, &shape, Hsla::default(), None);
        Some((laid, shape))
    }

    /// The row under a point of the window, with the field's rows and the point's place across
    /// them. Above the first row there is none, only the text's start, and below the last its end.
    fn row_under(
        &self,
        position: Point<Pixels>,
        window: &Window,
    ) -> Result<(Laid, usize, f32), usize> {
        let (Some(bounds), Some(field), Some((laid, shape))) =
            (self.last_bounds, &self.multiline, self.laid(window))
        else {
            return Err(0);
        };
        let y = f32::from(position.y - bounds.top()) + field.scroll;
        if y < 0. {
            return Err(0);
        }
        let row = (y / f32::from(shape.line)) as usize;
        if row >= laid.rows.len() {
            return Err(self.content.len());
        }
        Ok((laid, row, (position.x - bounds.left()).into()))
    }

    /// The offset under a point of the window, and whether it ends a wrapped row.
    pub(super) fn offset_under(&self, position: Point<Pixels>, window: &Window) -> (usize, bool) {
        match self.row_under(position, window) {
            Ok((laid, row, x)) => laid.offset_in(&self.content, row, x),
            Err(end) => (end, false),
        }
    }

    /// Where the letter under a point of the window starts, which a word or a line is taken by.
    fn letter_under(&self, position: Point<Pixels>, window: &Window) -> usize {
        match self.row_under(position, window) {
            Ok((laid, row, x)) => laid.letter_in(&self.content, row, x),
            Err(end) => end,
        }
    }

    /// Where a stretch of the text stands in the window, for an input method to put its list by.
    pub(super) fn range_bounds(
        &self,
        range: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &Window,
    ) -> Option<Bounds<Pixels>> {
        let (laid, shape) = self.laid(window)?;
        let scroll = self.multiline.as_ref()?.scroll;
        let (row, from) = laid.caret(range.start, false);
        let to = laid.x(row, range.end.clamp(range.start, laid.rows[row].range.end));
        let top = bounds.top() + shape.line * row as f32 - px(scroll);
        Some(Bounds::from_corners(
            point(bounds.left() + px(from), top),
            point(bounds.left() + px(to), top + shape.line),
        ))
    }

    /// Scrolls the rows to where `to` says, given where they are. Whether there is anything to
    /// scroll.
    fn scroll_rows(
        &mut self,
        to: impl FnOnce(f32) -> f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((laid, shape)) = self.laid(window) else {
            return false;
        };
        let Some(field) = &mut self.multiline else {
            return false;
        };
        let (count, line) = (laid.rows.len(), f32::from(shape.line));
        if count <= field.most {
            return false;
        }
        let view = rows::height(count, field.most, line);
        let scroll = rows::limit(to(field.scroll), count, line, view);
        if scroll != field.scroll {
            field.scroll = scroll;
            field.scrolled = Some(Instant::now());
            cx.notify();
        }
        true
    }

    fn wheel(&mut self, event: &ScrollWheelEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shape) = self
            .multiline
            .as_ref()
            .and_then(|field| field.shape.as_ref())
        else {
            return;
        };
        let by = f32::from(event.delta.pixel_delta(shape.line).y);
        // A field with nothing to scroll lets the wheel be.
        if by != 0. && self.scroll_rows(|scroll| scroll - by, window, cx) {
            cx.stop_propagation();
        }
    }

    /// A press in the field puts the caret there, a second one takes the word, and a third the
    /// line of the text; a drag goes on by the same. With Shift a press takes the nearer end of
    /// the selection to the pointer, by whatever the pointer made the selection by, and by letters
    /// once anything else has moved it.
    pub(super) fn press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selecting = true;
        let shift = event.modifiers.shift;
        let unit = match event.click_count {
            _ if shift => self
                .multiline
                .as_ref()
                .and_then(|field| field.grab.as_ref())
                .map_or(Unit::Letter, |grab| grab.unit),
            2 => Unit::Word,
            3.. => Unit::Line,
            _ => Unit::Letter,
        };
        let (there, upstream) = self.under(unit, event.position, window);
        let grab = if shift {
            let at = match unit {
                Unit::Letter => there.start,
                _ => self.letter_under(event.position, window),
            };
            Grab::shifted(unit, &self.content, &self.selected_range, at, &there)
        } else {
            Grab {
                unit,
                reach: Reach::From(there.clone()),
            }
        };
        let (selected, reversed) = grab.reaching(&there);
        self.take(grab, selected, reversed, upstream, cx);
    }

    /// What there is to take under a point of the window: by letters, the place between two of
    /// them that is nearest, and whether it ends a wrapped row; else the word or the line of the
    /// letter that lies there.
    fn under(&self, unit: Unit, position: Point<Pixels>, window: &Window) -> (Range<usize>, bool) {
        match unit {
            Unit::Letter => {
                let (offset, upstream) = self.offset_under(position, window);
                (offset..offset, upstream)
            }
            Unit::Word => {
                let letter = self.letter_under(position, window);
                (rows::word_at(&self.content, letter), false)
            }
            Unit::Line => {
                let letter = self.letter_under(position, window);
                (rows::line_at(&self.content, letter), false)
            }
        }
    }

    /// Selects what the pointer has taken, and keeps how it did so.
    fn take(
        &mut self,
        grab: Grab,
        selected: Range<usize>,
        reversed: bool,
        upstream: bool,
        cx: &mut Context<Self>,
    ) {
        self.selected_range = selected;
        self.selection_reversed = reversed;
        self.moved();
        if let Some(field) = &mut self.multiline {
            field.upstream = upstream;
            field.grab = Some(grab);
        }
        cx.notify();
    }

    fn drag(&mut self, event: &MouseMoveEvent, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selecting {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            self.selecting = false;
            return;
        }
        let Some(grab) = self.multiline.as_ref().and_then(|field| field.grab.clone()) else {
            return;
        };
        let (there, upstream) = self.under(grab.unit, event.position, window);
        let (selected, reversed) = grab.reaching(&there);
        // The pointer moves more often than what it has taken changes.
        let same = selected == self.selected_range
            && reversed == self.selection_reversed
            && self
                .multiline
                .as_ref()
                .is_some_and(|field| field.upstream == upstream);
        if !same {
            self.take(grab, selected, reversed, upstream, cx);
        }
    }

    /// The keys are about to take the selection back through the text, or on. If they hold
    /// neither end yet, as after the pointer, the one that lies the way they go is the one to move.
    pub(super) fn lead(&mut self, back: bool) {
        if !self.selected_range.is_empty()
            && let Some(field) = &mut self.multiline
            && !field.held
        {
            self.selection_reversed = back;
            // Where a row wraps, such an end stays on the row of the letters before it.
            field.upstream = !back;
        }
    }

    /// The keys have taken the selection somewhere, and go on holding the end they left.
    pub(super) fn hold(&mut self) {
        if let Some(field) = &mut self.multiline {
            field.held = true;
        }
    }

    /// Tells the history of a field of many lines that `range` of its text is about to give way
    /// to `new`.
    pub(super) fn about_to_replace(&mut self, range: &Range<usize>, new: &str, edit: Edit) {
        if let Some(field) = &mut self.multiline {
            let marked = self.marked_range.as_ref();
            field
                .history
                .change(&self.content, range, marked, new, edit);
        }
    }

    /// The same for what an input method goes on composing.
    pub(super) fn about_to_compose(&mut self, range: &Range<usize>, new: &str) {
        if let Some(field) = &mut self.multiline {
            let marked = self.marked_range.as_ref();
            field.history.compose(&self.content, range, marked, new);
        }
    }

    /// And for what it composed being left in the text as it is.
    pub(super) fn about_to_unmark(&mut self) {
        if let Some(field) = &mut self.multiline {
            field
                .history
                .composed(&self.content, self.marked_range.as_ref());
        }
    }

    /// Takes the last step in the history of a field of many lines back, or with `again` does the
    /// last one taken back once more.
    fn step_through(&mut self, again: bool, cx: &mut Context<Self>) {
        // While an input method composes, the text is in its hands.
        if self.marked_range.is_some() {
            return;
        }
        let Some(field) = &mut self.multiline else {
            return;
        };
        let step = if again {
            field.history.redo(&self.content)
        } else {
            field.history.undo(&self.content)
        };
        let Some((text, selected)) = step else {
            return;
        };
        self.content = text.into();
        self.selected_range = selected;
        self.selection_reversed = false;
        self.moved();
        cx.notify();
    }

    /// The text or the selection changed: the caret is to be seen where it now is.
    pub(super) fn moved(&mut self) {
        self.completion = None;
        if let Some(field) = &mut self.multiline {
            field.forget();
            field.follow = true;
        }
    }

    /// What a field of many lines adds to a field of one.
    pub(super) fn in_rows(&self, field: Div, cx: &mut Context<Self>) -> Div {
        field
            .flex_col()
            .key_context("AddressBar Multiline")
            .on_action(cx.listener(Self::go))
            .on_action(cx.listener(Self::erase))
            .on_action(cx.listener(Self::insert))
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .on_action(cx.listener(Self::scroll_to_edge))
            .on_scroll_wheel(cx.listener(Self::wheel))
            .child(Rows { input: cx.entity() })
    }
}

#[cfg(test)]
mod tests {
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
}
