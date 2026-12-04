//! A field of many lines, as the composer is. It grows with its text from one line to as many as
//! it is given, then scrolls, and the keys and the pointer go through it as they go through the
//! system's text view.

use std::{cell::Cell, ops::Range, time::Instant};

use gpui::{
    App, AvailableSpace, Bounds, ContentMask, Context, DispatchPhase, Div, Element, ElementId,
    ElementInputHandler, Entity, EntityInputHandler as _, Font, GlobalElementId, Hsla,
    InspectorElementId, IntoElement, KeyBinding, LayoutId, MouseButton, MouseDownEvent,
    MouseMoveEvent, PaintQuad, Pixels, Point, ScrollWheelEvent, ShapedLine, SharedString, Style,
    TextRun, UnderlineStyle, Window, fill, point, prelude::*, px, relative, rgba, size,
};

use super::{
    AddressBar, Backspace, Delete, Left, Right,
    rows::{self, Row},
};

/// How wide the caret is drawn, as in a field of one line.
const CARET: f32 = 1.5;
/// The scroller: its width, how far in from the edges it runs, and its least length.
const SCROLLER_WIDTH: f32 = 7.;
const SCROLLER_INSET: f32 = 2.;
const SCROLLER_LEAST: f32 = 18.;
/// For how many seconds the scroller stays after the field last scrolled, and in how many of the
/// last of them it fades.
const SCROLLER_STAY: f32 = 1.2;
const SCROLLER_FADE: f32 = 0.3;

/// Where a key takes the caret, or how far it erases.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Motion {
    Up,
    Down,
    WordBack,
    WordForward,
    RowStart,
    RowEnd,
    ParagraphStart,
    ParagraphEnd,
    ParagraphBack,
    ParagraphForward,
    TextStart,
    TextEnd,
}

impl Motion {
    fn goes_back(self) -> bool {
        matches!(
            self,
            Self::Up
                | Self::WordBack
                | Self::RowStart
                | Self::ParagraphStart
                | Self::ParagraphBack
                | Self::TextStart
        )
    }
}

/// Moves the caret, or with Shift takes the selection along.
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = field, no_json)]
pub(crate) struct Go {
    motion: Motion,
    extend: bool,
}

/// Erases the selection, or else from the caret to where the motion leads.
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = field, no_json)]
pub(crate) struct Erase {
    motion: Motion,
}

/// Puts a new line or a tab where the selection is.
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = field, no_json)]
pub(crate) struct Insert {
    text: &'static str,
}

/// Scrolls to the first row or the last, and leaves the caret where it is.
#[derive(Clone, Debug, PartialEq, gpui::Action)]
#[action(namespace = field, no_json)]
pub(crate) struct ScrollToEdge {
    last: bool,
}

/// The keys of a field of many lines. They are bound after all others, so that in such a field
/// they come before those of a field of one line, and before the browser's.
pub(crate) fn key_bindings() -> Vec<KeyBinding> {
    let field = Some("Multiline");
    let go = |keys: &str, motion: Motion, extend: bool| {
        KeyBinding::new(keys, Go { motion, extend }, field)
    };
    // A motion, and the same one with Shift, which selects.
    let both = |keys: &str, motion: Motion| {
        [
            go(keys, motion, false),
            go(&format!("shift-{keys}"), motion, true),
        ]
    };
    let erase = |keys: &str, motion: Motion| KeyBinding::new(keys, Erase { motion }, field);
    let new_line = |keys: &str| KeyBinding::new(keys, Insert { text: "\n" }, field);
    let mut bindings = vec![
        new_line("shift-enter"),
        new_line("alt-enter"),
        new_line("alt-shift-enter"),
        new_line("ctrl-enter"),
        KeyBinding::new("tab", Insert { text: "\t" }, field),
        KeyBinding::new("shift-backspace", Backspace, field),
        KeyBinding::new("shift-delete", Delete, field),
    ];
    bindings.extend(both("up", Motion::Up));
    bindings.extend(both("down", Motion::Down));
    if cfg!(target_os = "macos") {
        bindings.extend(both("alt-left", Motion::WordBack));
        bindings.extend(both("alt-right", Motion::WordForward));
        bindings.extend(both("cmd-left", Motion::RowStart));
        bindings.extend(both("cmd-right", Motion::RowEnd));
        bindings.extend(both("alt-up", Motion::ParagraphBack));
        bindings.extend(both("alt-down", Motion::ParagraphForward));
        bindings.extend(both("cmd-up", Motion::TextStart));
        bindings.extend(both("cmd-down", Motion::TextEnd));
        bindings.extend(both("ctrl-a", Motion::ParagraphStart));
        bindings.extend(both("ctrl-e", Motion::ParagraphEnd));
        bindings.extend([
            // Home and End only scroll; with Shift they select to the text's ends.
            KeyBinding::new("home", ScrollToEdge { last: false }, field),
            KeyBinding::new("end", ScrollToEdge { last: true }, field),
            go("shift-home", Motion::TextStart, true),
            go("shift-end", Motion::TextEnd, true),
            erase("alt-backspace", Motion::WordBack),
            erase("alt-delete", Motion::WordForward),
            erase("cmd-backspace", Motion::RowStart),
            erase("ctrl-k", Motion::ParagraphEnd),
            go("ctrl-p", Motion::Up, false),
            go("ctrl-n", Motion::Down, false),
            KeyBinding::new("ctrl-b", Left, field),
            KeyBinding::new("ctrl-f", Right, field),
            KeyBinding::new("ctrl-h", Backspace, field),
            KeyBinding::new("ctrl-d", Delete, field),
        ]);
    } else {
        bindings.extend(both("ctrl-left", Motion::WordBack));
        bindings.extend(both("ctrl-right", Motion::WordForward));
        bindings.extend(both("home", Motion::RowStart));
        bindings.extend(both("end", Motion::RowEnd));
        bindings.extend(both("ctrl-home", Motion::TextStart));
        bindings.extend(both("ctrl-end", Motion::TextEnd));
        bindings.extend([
            erase("ctrl-backspace", Motion::WordBack),
            erase("ctrl-delete", Motion::WordForward),
        ]);
    }
    bindings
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

/// What the rows of a field are measured by.
#[derive(Clone)]
struct Shape {
    font: Font,
    size: Pixels,
    line: Pixels,
    width: Pixels,
}

impl Shape {
    /// The text's style where the field is drawn.
    fn of(window: &Window, width: Pixels) -> Self {
        let style = window.text_style();
        Self {
            font: style.font(),
            size: style.font_size.to_pixels(window.rem_size()),
            line: window.line_height(),
            width,
        }
    }
}

/// How a row is drawn: what an input method is still composing is underlined. `at` is where the
/// row starts in the field's text.
fn runs(
    row: &str,
    at: usize,
    marked: Option<&Range<usize>>,
    font: &Font,
    color: Hsla,
) -> Vec<TextRun> {
    let plain = TextRun {
        len: row.len(),
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let Some(marked) = marked else {
        return vec![plain];
    };
    let from = marked.start.saturating_sub(at).min(row.len());
    let to = marked.end.saturating_sub(at).clamp(from, row.len());
    [(from, false), (to - from, true), (row.len() - to, false)]
        .into_iter()
        .filter(|&(len, _)| len > 0)
        .map(|(len, composed)| TextRun {
            len,
            underline: composed.then(|| UnderlineStyle {
                color: Some(color),
                thickness: px(1.),
                wavy: false,
            }),
            ..plain.clone()
        })
        .collect()
}

/// Where a line of the text, which holds no newline, breaks in the field.
fn breaks(window: &Window, line: &str, shape: &Shape) -> Vec<Range<usize>> {
    let unbroken = window.text_system().shape_line(
        SharedString::from(line.to_owned()),
        shape.size,
        &runs(line, 0, None, &shape.font, Hsla::default()),
        None,
    );
    // The shaped line looks a place up by walking from its start: they are listed once instead.
    let mut places: Vec<(usize, f32)> = unbroken
        .runs
        .iter()
        .flat_map(|run| &run.glyphs)
        .map(|glyph| (glyph.index, f32::from(glyph.position.x)))
        .collect();
    places.sort_unstable_by_key(|&(at, _)| at);
    let end = f32::from(unbroken.width);
    rows::wrap(line, shape.width.into(), |at| {
        let next = places.partition_point(|&(index, _)| index < at);
        places.get(next).map_or(end, |&(_, x)| x)
    })
}

/// A text broken into the rows of a field, each shaped on its own.
struct Laid {
    rows: Vec<Row>,
    lines: Vec<ShapedLine>,
}

impl Laid {
    fn new(
        window: &Window,
        text: &str,
        shape: &Shape,
        color: Hsla,
        marked: Option<&Range<usize>>,
    ) -> Self {
        let mut laid = Self {
            rows: Vec::new(),
            lines: Vec::new(),
        };
        let mut start = 0;
        for paragraph in text.split('\n') {
            let parts = breaks(window, paragraph, shape);
            let last = parts.len() - 1;
            for (index, part) in parts.into_iter().enumerate() {
                let range = start + part.start..start + part.end;
                let row = SharedString::from(text[range.clone()].to_owned());
                let runs = runs(&row, range.start, marked, &shape.font, color);
                laid.lines.push(
                    window
                        .text_system()
                        .shape_line(row, shape.size, &runs, None),
                );
                laid.rows.push(Row {
                    range,
                    wraps: index < last,
                });
            }
            start += paragraph.len() + 1;
        }
        laid
    }

    /// The place across a row of an offset in it.
    fn x(&self, row: usize, offset: usize) -> f32 {
        self.lines[row]
            .x_for_index(offset - self.rows[row].range.start)
            .into()
    }

    /// The row the caret stands in, and its place across it.
    fn caret(&self, offset: usize, upstream: bool) -> (usize, f32) {
        let row = rows::row_of(&self.rows, offset, upstream);
        (row, self.x(row, offset))
    }

    /// The offset in a row nearest to a place across it, and whether it ends a wrapped row.
    fn offset_in(&self, text: &str, row: usize, x: f32) -> (usize, bool) {
        let Row { range, wraps } = &self.rows[row];
        let offset = range.start
            + rows::closest(&text[range.clone()], x, |at| {
                self.lines[row].x_for_index(at).into()
            });
        (offset, *wraps && offset == range.end)
    }
}

/// Where a motion leads.
struct Place {
    offset: usize,
    upstream: bool,
    column: Option<f32>,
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

    fn destination(&self, motion: Motion, from: usize, window: &Window) -> Option<Place> {
        let field = self.multiline.as_ref()?;
        let text = self.content.as_ref();
        let at = |offset| {
            Some(Place {
                offset,
                upstream: false,
                column: None,
            })
        };
        match motion {
            Motion::WordBack => at(rows::word_before(text, from)),
            Motion::WordForward => at(rows::word_after(text, from)),
            Motion::ParagraphStart => at(rows::paragraph_start(text, from)),
            Motion::ParagraphEnd => at(rows::paragraph_end(text, from)),
            // At that end of its paragraph already, on to the next one's.
            Motion::ParagraphBack => {
                let start = rows::paragraph_start(text, from);
                at(if start == from && start > 0 {
                    rows::paragraph_start(text, from - 1)
                } else {
                    start
                })
            }
            Motion::ParagraphForward => {
                let end = rows::paragraph_end(text, from);
                at(if end == from && end < text.len() {
                    rows::paragraph_end(text, from + 1)
                } else {
                    end
                })
            }
            Motion::TextStart => at(0),
            Motion::TextEnd => at(text.len()),
            Motion::RowStart | Motion::RowEnd | Motion::Up | Motion::Down => {
                let (laid, _) = self.laid(window)?;
                let (row, x) = laid.caret(from, field.upstream && from == self.cursor_offset());
                let Row { range, wraps } = &laid.rows[row];
                match motion {
                    Motion::RowStart => at(range.start),
                    Motion::RowEnd => Some(Place {
                        offset: range.end,
                        upstream: *wraps,
                        column: None,
                    }),
                    _ => {
                        let column = field.column.unwrap_or(x);
                        let next = if motion == Motion::Up {
                            row.checked_sub(1)
                        } else {
                            Some(row + 1).filter(|&next| next < laid.rows.len())
                        };
                        // Past the first row is the text's start, and past the last its end.
                        let (offset, upstream) = match next {
                            Some(next) => laid.offset_in(text, next, column),
                            None if motion == Motion::Up => (0, false),
                            None => (text.len(), false),
                        };
                        Some(Place {
                            offset,
                            upstream,
                            column: Some(column),
                        })
                    }
                }
            }
        }
    }

    fn go(&mut self, action: &Go, window: &mut Window, cx: &mut Context<Self>) {
        // Without Shift, a motion leaves a selection from the side that lies its way.
        let from = if action.extend || self.selected_range.is_empty() {
            self.cursor_offset()
        } else if action.motion.goes_back() {
            self.selected_range.start
        } else {
            self.selected_range.end
        };
        let Some(place) = self.destination(action.motion, from, window) else {
            return;
        };
        if action.extend {
            self.select_to(place.offset, cx);
        } else {
            self.move_to(place.offset, cx);
        }
        if let Some(field) = &mut self.multiline {
            field.upstream = place.upstream;
            field.column = place.column;
        }
    }

    fn erase(&mut self, action: &Erase, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            let caret = self.cursor_offset();
            let Some(place) = self.destination(action.motion, caret, window) else {
                return;
            };
            let mut other = place.offset;
            // As far as it reaches already, the newline there goes.
            if other == caret {
                other = if action.motion.goes_back() {
                    self.previous_boundary(caret)
                } else {
                    self.next_boundary(caret)
                };
            }
            self.selected_range = caret.min(other)..caret.max(other);
            self.selection_reversed = false;
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn insert(&mut self, action: &Insert, window: &mut Window, cx: &mut Context<Self>) {
        // A key that comes while an input method still composes is the input method's.
        if self.marked_range.is_none() {
            self.replace_text_in_range(None, action.text, window, cx);
        }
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

    fn scroll_to_edge(
        &mut self,
        action: &ScrollToEdge,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let edge = if action.last { f32::MAX } else { 0. };
        self.scroll_rows(|_| edge, window, cx);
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

/// The rows of the field, as tall as they are up to the most it shows.
struct Rows {
    input: Entity<AddressBar>,
}

#[derive(Default)]
struct Painted {
    line: Pixels,
    lines: Vec<(Point<Pixels>, ShapedLine)>,
    selection: Vec<PaintQuad>,
    caret: Option<PaintQuad>,
    scroller: Option<PaintQuad>,
}

impl IntoElement for Rows {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Rows {
    type RequestLayoutState = ();
    type PrepaintState = Painted;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        let shape = Shape::of(window, px(0.));
        let input = self.input.clone();
        // How tall the field stands hangs on how wide it is.
        let layout = window.request_measured_layout(style, move |known, available, window, cx| {
            let width = known.width.or(match available.width {
                AvailableSpace::Definite(width) => Some(width),
                _ => None,
            });
            let input = input.read(cx);
            let most = input.multiline.as_ref().map_or(1, |field| field.most);
            let count = match width {
                Some(width) if !input.content.is_empty() => {
                    let shape = Shape {
                        width,
                        ..shape.clone()
                    };
                    input
                        .content
                        .split('\n')
                        .map(|line| breaks(window, line, &shape).len())
                        .sum()
                }
                _ => 1,
            };
            size(
                width.unwrap_or_default(),
                px(rows::height(count, most, shape.line.into())),
            )
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Painted {
        let shape = Shape::of(window, bounds.size.width);
        let ink = window.text_style().color;
        let input = self.input.read(cx);
        let Some(field) = &input.multiline else {
            return Painted::default();
        };
        let empty = input.content.is_empty();
        let (text, color) = if empty {
            let faint = field.faint.get().unwrap_or(Hsla {
                a: input.placeholder_strength,
                ..ink
            });
            (input.placeholder.clone(), faint)
        } else {
            (input.content.clone(), ink)
        };
        let marked = input.marked_range.as_ref().filter(|_| !empty);
        let laid = Laid::new(window, &text, &shape, color, marked);
        let focused = input.focus_handle.is_focused(window);
        let line = f32::from(shape.line);
        let (width, view) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        // The placeholder is not the field's text: it shows one row, with the caret at its start.
        let count = if empty { 1 } else { laid.rows.len() };
        let (row, x) = if empty {
            (0, 0.)
        } else {
            laid.caret(input.cursor_offset(), field.upstream)
        };
        let scroll = if field.follow {
            rows::reveal(field.scroll, row, line, view)
        } else {
            field.scroll
        };
        let scroll = rows::limit(scroll, count, line, view);
        let top = |row: usize| bounds.top() + px(row as f32 * line - scroll);
        let shown = |row: usize| {
            row < count && (row + 1) as f32 * line > scroll && (row as f32) * line < scroll + view
        };
        let selection = laid
            .rows
            .iter()
            .enumerate()
            .filter(|&(index, _)| focused && !empty && shown(index))
            .filter_map(|(index, row)| {
                let (from, to) =
                    rows::highlight(row, &input.selected_range, text.len(), width, |at| {
                        laid.lines[index].x_for_index(at).into()
                    })?;
                Some(fill(
                    Bounds::from_corners(
                        point(bounds.left() + px(from), top(index)),
                        point(bounds.left() + px(to), top(index) + shape.line),
                    ),
                    rgba(0x3d6cf540),
                ))
            })
            .collect();
        // The caret stays inside the field, also after spaces that hang past its edge.
        let caret = (focused && input.selected_range.is_empty()).then(|| {
            let x = x.min(width - CARET).max(0.);
            fill(
                Bounds::new(
                    point(bounds.left() + px(x), top(row)),
                    size(px(CARET), shape.line),
                ),
                ink,
            )
        });
        let lines = laid
            .lines
            .into_iter()
            .enumerate()
            .filter(|&(index, _)| shown(index))
            .map(|(index, line)| (point(bounds.left(), top(index)), line))
            .collect();
        let painted_line = shape.line;
        let scrolled = self.input.update(cx, |input, _| {
            input.last_bounds = Some(bounds);
            let field = input.multiline.as_mut()?;
            // The scroller shows when the caret draws the rows along, as under the wheel.
            if field.follow && field.scroll != scroll {
                field.scrolled = Some(Instant::now());
            }
            field.follow = false;
            field.scroll = scroll;
            field.shape = Some(shape);
            field.scrolled
        });
        Painted {
            line: painted_line,
            lines,
            selection,
            caret,
            scroller: scrolled
                .and_then(|when| scroller(bounds, count as f32 * line, scroll, when, ink)),
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        painted: &mut Painted,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for quad in painted.selection.drain(..) {
                window.paint_quad(quad);
            }
            for (origin, line) in &painted.lines {
                line.paint(*origin, painted.line, window, cx).ok();
            }
            if let Some(caret) = painted.caret.take() {
                window.paint_quad(caret);
            }
            if let Some(scroller) = painted.scroller.take() {
                window.paint_quad(scroller);
                window.request_animation_frame();
            }
        });
        // A drag goes on selecting wherever the pointer is taken.
        if self.input.read(cx).selecting {
            let input = self.input.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble {
                    input.update(cx, |input, cx| input.drag(event, window, cx));
                }
            });
        }
    }
}

/// The scroller of a field with more rows than it shows: there while it scrolls, then gone.
fn scroller(
    bounds: Bounds<Pixels>,
    content: f32,
    scroll: f32,
    scrolled: Instant,
    ink: Hsla,
) -> Option<PaintQuad> {
    let view = f32::from(bounds.size.height);
    let age = scrolled.elapsed().as_secs_f32();
    if content <= view || age >= SCROLLER_STAY {
        return None;
    }
    let track = view - 2. * SCROLLER_INSET;
    let length = (view / content * track).max(SCROLLER_LEAST).min(track);
    let top = SCROLLER_INSET + scroll / (content - view) * (track - length);
    let strength = 0.4 * ((SCROLLER_STAY - age) / SCROLLER_FADE).min(1.);
    Some(
        fill(
            Bounds::new(
                point(bounds.right() - px(SCROLLER_WIDTH), bounds.top() + px(top)),
                size(px(SCROLLER_WIDTH), px(length)),
            ),
            Hsla { a: strength, ..ink },
        )
        .corner_radii(px(SCROLLER_WIDTH / 2.)),
    )
}

#[cfg(test)]
mod tests {
    use gpui::{Action, KeyContext, Keymap, Keystroke};

    use super::*;
    use crate::{
        address_bar::{NextSuggestion, Submit},
        keymap::Back,
    };

    /// What a key does first in a field of many lines, among the keys bound before the field's.
    fn done_by(keys: &str) -> Box<dyn Action> {
        let mut bindings = vec![
            KeyBinding::new("enter", Submit, Some("AddressBar")),
            KeyBinding::new("down", NextSuggestion, Some("AddressBar")),
            KeyBinding::new("alt-left", Back, None),
        ];
        bindings.extend(key_bindings());
        let contexts =
            ["Browser", "AddressBar Multiline"].map(|context| KeyContext::parse(context).unwrap());
        let (found, _) =
            Keymap::new(bindings).bindings_for_input(&[Keystroke::parse(keys).unwrap()], &contexts);
        found[0].action().boxed_clone()
    }

    fn is(done: Box<dyn Action>, action: impl Action) -> bool {
        done.partial_eq(&action)
    }

    #[test]
    fn return_sends_and_shift_return_starts_a_line() {
        assert!(is(done_by("enter"), Submit));
        for keys in ["shift-enter", "alt-enter", "ctrl-enter"] {
            assert!(is(done_by(keys), Insert { text: "\n" }), "{keys}");
        }
    }

    #[test]
    fn the_arrows_move_the_caret_before_anything_else_takes_them() {
        let down = Go {
            motion: Motion::Down,
            extend: false,
        };
        assert!(is(done_by("down"), down));
        let word = Go {
            motion: Motion::WordBack,
            extend: false,
        };
        let keys = if cfg!(target_os = "macos") {
            "alt-left"
        } else {
            "ctrl-left"
        };
        assert!(is(done_by(keys), word));
    }
}
