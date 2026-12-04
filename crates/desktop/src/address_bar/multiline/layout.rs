use std::{ops::Range, time::Instant};

use gpui::{
    App, AvailableSpace, Bounds, ContentMask, DispatchPhase, Element, ElementId,
    ElementInputHandler, Entity, Font, GlobalElementId, Hsla, InspectorElementId, IntoElement,
    LayoutId, MouseMoveEvent, PaintQuad, Pixels, Point, ShapedLine, SharedString, Style, TextRun,
    UnderlineStyle, Window, fill, point, px, relative, rgba, size,
};
use unicode_segmentation::UnicodeSegmentation as _;

use super::super::rows::Row;
use super::{AddressBar, rows};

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

/// What the rows of a field are measured by.
#[derive(Clone)]
pub(super) struct Shape {
    font: Font,
    size: Pixels,
    pub(super) line: Pixels,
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
pub(super) struct Laid {
    pub(super) rows: Vec<Row>,
    lines: Vec<ShapedLine>,
}

impl Laid {
    pub(super) fn new(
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
    pub(super) fn x(&self, row: usize, offset: usize) -> f32 {
        self.lines[row]
            .x_for_index(offset - self.rows[row].range.start)
            .into()
    }

    /// The row the caret stands in, and its place across it.
    pub(super) fn caret(&self, offset: usize, upstream: bool) -> (usize, f32) {
        let row = rows::row_of(&self.rows, offset, upstream);
        (row, self.x(row, offset))
    }

    /// Where the letter under a place across a row starts. Past the end of a wrapped row that is
    /// the row's last letter, and past the end of a line of the text, where the line ends.
    pub(super) fn letter_in(&self, text: &str, row: usize, x: f32) -> usize {
        let Row { range, wraps } = &self.rows[row];
        let held = &text[range.clone()];
        let found = rows::under(held, x, |at| self.lines[row].x_for_index(at).into());
        match found {
            Some(at) => range.start + at,
            None if *wraps => held
                .grapheme_indices(true)
                .next_back()
                .map_or(range.end, |(at, _)| range.start + at),
            None => range.end,
        }
    }

    /// The offset in a row nearest to a place across it, and whether it ends a wrapped row.
    pub(super) fn offset_in(&self, text: &str, row: usize, x: f32) -> (usize, bool) {
        let Row { range, wraps } = &self.rows[row];
        let offset = range.start
            + rows::closest(&text[range.clone()], x, |at| {
                self.lines[row].x_for_index(at).into()
            });
        (offset, *wraps && offset == range.end)
    }
}

/// The rows of the field, as tall as they are up to the most it shows.
pub(super) struct Rows {
    pub(super) input: Entity<AddressBar>,
}

#[derive(Default)]
pub(super) struct Painted {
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
