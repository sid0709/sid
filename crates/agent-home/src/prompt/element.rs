use gpui::{AvailableSpace, ContentMask};

use super::*;

/// The most rows a field of several lines grows to; past them its text scrolls with the cursor.
pub(super) const MOST_ROWS: f32 = 8.;

pub(super) struct PromptElement {
    pub(super) input: Entity<AgentPrompt>,
}

pub(super) struct PromptPaint {
    lines: Lines,
    /// How far the text is drawn up, to keep the cursor's row in sight.
    scroll: Pixels,
    cursor: Option<PaintQuad>,
    selection: Vec<PaintQuad>,
}

impl AgentPrompt {
    /// The text drawn, the placeholder while there is none, in runs: the part the input method marks underlined.
    fn text_runs(&self, window: &Window) -> (SharedString, Vec<TextRun>) {
        let style = window.text_style();
        let (display, color) = if self.content.is_empty() {
            (self.placeholder.clone(), self.placeholder_color)
        } else {
            (self.drawn(), style.color)
        };
        let base = TextRun {
            len: display.len(),
            font: style.font(),
            color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let runs = if let Some(marked) = self
            .marked_range
            .as_ref()
            .map(|marked| self.drawn_offset(marked.start)..self.drawn_offset(marked.end))
        {
            vec![
                TextRun {
                    len: marked.start,
                    ..base.clone()
                },
                TextRun {
                    len: marked.end.saturating_sub(marked.start),
                    underline: Some(UnderlineStyle {
                        color: Some(base.color),
                        thickness: px(1.0),
                        wavy: false,
                    }),
                    ..base.clone()
                },
                TextRun {
                    len: display.len().saturating_sub(marked.end),
                    ..base
                },
            ]
            .into_iter()
            .filter(|run| run.len > 0)
            .collect()
        } else {
            vec![base]
        };
        (display, runs)
    }
}

impl IntoElement for PromptElement {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for PromptElement {
    type RequestLayoutState = ();
    type PrepaintState = PromptPaint;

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
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let input = self.input.read(cx);
        let line_height = window.line_height();
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        if !input.multiline {
            style.size.height = line_height.into();
            return (window.request_layout(style, [], cx), ());
        }
        // As tall as the text wrapped at the width the field is given, up to `MOST_ROWS`.
        let (text, runs) = input.text_runs(window);
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let layout = window.request_measured_layout(style, move |known, available, window, _| {
            let width = known.width.or(match available.width {
                AvailableSpace::Definite(width) => Some(width),
                _ => None,
            });
            let lines = Lines::shape(text.clone(), &runs, font_size, line_height, width, window);
            size(
                width.unwrap_or_default(),
                lines.height().min(line_height * MOST_ROWS),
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
    ) -> PromptPaint {
        let input = self.input.read(cx);
        let line_height = window.line_height();
        let (text, runs) = input.text_runs(window);
        let font_size = window.text_style().font_size.to_pixels(window.rem_size());
        let width = input.multiline.then_some(bounds.size.width);
        let lines = Lines::shape(text, &runs, font_size, line_height, width, window);
        // The cursor's row stays in sight: the text is drawn up as far as it needs, and no further than its end.
        let cursor = lines.position(input.drawn_offset(input.cursor_offset()));
        let shown = bounds.size.height;
        let mut scroll = input.scroll;
        if cursor.y < scroll {
            scroll = cursor.y;
        }
        if cursor.y + line_height > scroll + shown {
            scroll = cursor.y + line_height - shown;
        }
        let scroll = scroll.min(lines.height() - shown).max(px(0.));
        let origin = point(bounds.left(), bounds.top() - scroll);
        let (selection, cursor) = if input.selected_range.is_empty() {
            (
                Vec::new(),
                Some(fill(
                    Bounds::new(
                        point(origin.x + cursor.x, origin.y + cursor.y),
                        size(px(1.5), line_height),
                    ),
                    input.accent,
                )),
            )
        } else {
            let covered = lines.covered(
                input.drawn_offset(input.selected_range.start),
                input.drawn_offset(input.selected_range.end),
                bounds.size.width,
            );
            (
                covered
                    .into_iter()
                    .map(|part| {
                        fill(
                            Bounds::new(
                                point(origin.x + part.origin.x, origin.y + part.origin.y),
                                part.size,
                            ),
                            input.selection_color,
                        )
                    })
                    .collect(),
                None,
            )
        };
        PromptPaint {
            lines,
            scroll,
            cursor,
            selection,
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepaint: &mut PromptPaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let focus_handle = self.input.read(cx).focus_handle.clone();
        window.handle_input(
            &focus_handle,
            ElementInputHandler::new(bounds, self.input.clone()),
            cx,
        );
        let focused = focus_handle.is_focused(window);
        let origin = point(bounds.left(), bounds.top() - prepaint.scroll);
        // Rows scrolled out of the field are not drawn over what lies above or below it.
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            if focused {
                for part in prepaint.selection.drain(..) {
                    window.paint_quad(part);
                }
            }
            prepaint.lines.paint(origin, window, cx);
            if focused && let Some(cursor) = prepaint.cursor.take() {
                window.paint_quad(cursor);
            }
        });
        self.input.update(cx, |input, _| {
            input.last_lines = Some(prepaint.lines.clone());
            input.last_bounds = Some(bounds);
            input.scroll = prepaint.scroll;
        });
    }
}
