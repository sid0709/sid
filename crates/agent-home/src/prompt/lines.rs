//! The prompt's text in lines: each line the person broke (Shift-Return) wrapped to the field's width, where an offset
//! into the drawn text stands on screen and which offset a point stands for, and the keys that move between rows.

use gpui::{TextAlign, WrappedLine};

use super::*;

/// The drawn text, laid out: its lines, each wrapped into rows, one row tall each.
#[derive(Clone)]
pub(super) struct Lines {
    lines: Vec<WrappedLine>,
    pub(super) line_height: Pixels,
}

impl Lines {
    /// `text` in `runs`, wrapped at `width` when there is one (a field of several rows), else in one row.
    pub(super) fn shape(
        text: SharedString,
        runs: &[TextRun],
        font_size: Pixels,
        line_height: Pixels,
        width: Option<Pixels>,
        window: &Window,
    ) -> Self {
        let lines = window
            .text_system()
            .shape_text(text, font_size, runs, width, None)
            .map(|lines| lines.into_vec())
            .unwrap_or_default();
        Self { lines, line_height }
    }

    /// How tall the text is: a row at least.
    pub(super) fn height(&self) -> Pixels {
        self.lines
            .iter()
            .fold(px(0.), |height, line| {
                height + line.size(self.line_height).height
            })
            .max(self.line_height)
    }

    /// Where `offset` into the drawn text stands, from the text's top left: the top of its row.
    pub(super) fn position(&self, offset: usize) -> Point<Pixels> {
        let mut start = 0;
        let mut top = px(0.);
        for line in &self.lines {
            let end = start + line.len();
            if offset <= end {
                let at = line
                    .position_for_index(offset - start, self.line_height)
                    .unwrap_or_default();
                return point(at.x, top + at.y);
            }
            // Past the line and the break after it.
            start = end + 1;
            top += line.size(self.line_height).height;
        }
        point(px(0.), top)
    }

    /// The offset into the drawn text nearest to `position`, from the text's top left.
    pub(super) fn offset(&self, position: Point<Pixels>) -> usize {
        let mut start = 0;
        let mut top = px(0.);
        for (index, line) in self.lines.iter().enumerate() {
            let height = line.size(self.line_height).height;
            if position.y < top + height || index + 1 == self.lines.len() {
                let y = f32::from(position.y - top)
                    .min(f32::from(height) - 1.)
                    .max(0.);
                let (Ok(found) | Err(found)) =
                    line.closest_index_for_position(point(position.x, px(y)), self.line_height);
                return start + found.min(line.len());
            }
            start += line.len() + 1;
            top += height;
        }
        0
    }

    /// What a selection from `start` to `end` covers, from the text's top left: a part of a row, or the rest of its
    /// first row, the rows between, and the beginning of its last.
    pub(super) fn covered(&self, start: usize, end: usize, width: Pixels) -> Vec<Bounds<Pixels>> {
        let (from, to) = (self.position(start), self.position(end));
        let row = self.line_height;
        if from.y == to.y {
            return vec![Bounds::from_corners(from, point(to.x, to.y + row))];
        }
        let mut covered = vec![Bounds::from_corners(from, point(width, from.y + row))];
        if to.y > from.y + row {
            covered.push(Bounds::from_corners(
                point(px(0.), from.y + row),
                point(width, to.y),
            ));
        }
        covered.push(Bounds::from_corners(
            point(px(0.), to.y),
            point(to.x, to.y + row),
        ));
        covered
    }

    /// Draws the text with its top left at `origin`.
    pub(super) fn paint(&self, origin: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let mut top = origin.y;
        for line in &self.lines {
            line.paint(
                point(origin.x, top),
                self.line_height,
                TextAlign::Left,
                None,
                window,
                cx,
            )
            .ok();
            top += line.size(self.line_height).height;
        }
    }
}

impl AgentPrompt {
    /// Breaks the line where the cursor is, in a field of several rows; a field of one row keeps to one.
    pub(super) fn newline(
        &mut self,
        _: &PromptNewline,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.multiline {
            self.replace_text_in_range(None, "\n", window, cx);
        }
    }

    pub(super) fn up(&mut self, _: &PromptUp, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.a_row_away(-1.);
        self.move_to(to, cx);
    }

    pub(super) fn down(&mut self, _: &PromptDown, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.a_row_away(1.);
        self.move_to(to, cx);
    }

    pub(super) fn select_up(&mut self, _: &PromptSelectUp, _: &mut Window, cx: &mut Context<Self>) {
        let to = self.a_row_away(-1.);
        self.select_to(to, cx);
    }

    pub(super) fn select_down(
        &mut self,
        _: &PromptSelectDown,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let to = self.a_row_away(1.);
        self.select_to(to, cx);
    }

    /// Where the cursor goes on the row above (`-1`) or below (`1`) its own: under where Up and Down began, as an
    /// editor keeps it across shorter rows. Past the first row it goes to the start, past the last to the end, as a
    /// text field has it.
    fn a_row_away(&mut self, rows: f32) -> usize {
        let cursor = self.cursor_offset();
        let edge = if rows < 0. { 0 } else { self.content.len() };
        let Some(lines) = self.last_lines.as_ref() else {
            return edge;
        };
        let at = lines.position(self.drawn_offset(cursor));
        // The place Up and Down began at, while the cursor is still where they left it.
        let x = match self.row_goal {
            Some((x, left)) if left == cursor => x,
            _ => at.x,
        };
        let y = at.y + lines.line_height * rows + lines.line_height / 2.;
        let to = if y < px(0.) || y >= lines.height() {
            edge
        } else {
            self.content_offset(lines.offset(point(x, y)))
        };
        self.row_goal = Some((x, to));
        to
    }
}
