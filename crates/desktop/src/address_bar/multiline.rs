//! A field of many lines, as the composer is. It grows with its text from one line to as many as
//! it is given, then scrolls, and the keys and the pointer go through it as they go through the
//! system's text view.

mod keys;
mod layout;

pub(crate) use keys::key_bindings;

use layout::{Laid, Rows, Shape};

use std::{cell::Cell, ops::Range, time::Instant};

use gpui::{
    Bounds, Context, Div, Hsla, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point,
    ScrollWheelEvent, Window, point, prelude::*, px,
};

use super::{AddressBar, rows};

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
        }
    }

    /// The caret is somewhere new, which it holds to nothing of.
    pub(super) fn forget(&mut self) {
        self.column = None;
        self.upstream = false;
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

    /// The offset under a point of the window, and whether it ends a wrapped row.
    pub(super) fn offset_under(&self, position: Point<Pixels>, window: &Window) -> (usize, bool) {
        let (Some(bounds), Some(field), Some((laid, shape))) =
            (self.last_bounds, &self.multiline, self.laid(window))
        else {
            return (0, false);
        };
        let y = f32::from(position.y - bounds.top()) + field.scroll;
        if y < 0. {
            return (0, false);
        }
        let row = (y / f32::from(shape.line)) as usize;
        if row >= laid.rows.len() {
            return (self.content.len(), false);
        }
        laid.offset_in(&self.content, row, (position.x - bounds.left()).into())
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

    /// A press in the field puts the caret there, or with Shift takes the selection to it. A
    /// second press takes the word, and a third the line of the text.
    pub(super) fn press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (offset, upstream) = self.offset_under(event.position, window);
        match event.click_count {
            2 => self.select(rows::word_at(&self.content, offset), cx),
            3.. => {
                let start = rows::paragraph_start(&self.content, offset);
                let end = rows::paragraph_end(&self.content, offset) + 1;
                self.select(start..end.min(self.content.len()), cx);
            }
            _ => {
                self.selecting = true;
                if event.modifiers.shift {
                    self.select_to(offset, cx);
                } else {
                    self.move_to(offset, cx);
                }
                if let Some(field) = &mut self.multiline {
                    field.upstream = upstream;
                }
            }
        }
    }

    fn select(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        self.selected_range = range;
        self.selection_reversed = false;
        self.moved();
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
        let (offset, upstream) = self.offset_under(event.position, window);
        if offset != self.cursor_offset() {
            self.select_to(offset, cx);
            if let Some(field) = &mut self.multiline {
                field.upstream = upstream;
            }
        }
    }

    /// The text or the selection changed: the caret is to be seen where it now is.
    pub(super) fn moved(&mut self) {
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
            .on_action(cx.listener(Self::scroll_to_edge))
            .on_scroll_wheel(cx.listener(Self::wheel))
            .child(Rows { input: cx.entity() })
    }
}
