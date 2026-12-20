use gpui::{Bounds, Context, EntityInputHandler, Pixels, Point, UTF16Selection, Window, point};
use std::ops::Range;

use super::{AddressBar, multiline::Edit};

impl AddressBar {
    /// Puts `new` in the place of what is composed or selected, as `edit` would.
    pub(super) fn put(&mut self, new: &str, edit: Edit, cx: &mut Context<Self>) {
        let range = self
            .marked_range
            .clone()
            .unwrap_or(self.selected_range.clone());
        self.replace(range, new, edit, cx);
    }

    fn replace(&mut self, range: Range<usize>, new: &str, edit: Edit, cx: &mut Context<Self>) {
        self.about_to_replace(&range, new, edit);
        self.content =
            (self.content[..range.start].to_owned() + new + &self.content[range.end..]).into();
        let cursor = range.start + new.len();
        self.selected_range = cursor..cursor;
        self.marked_range = None;
        self.selection_reversed = false;
        self.moved();
        self.typed_now = matches!(edit, Edit::Typed) && !new.is_empty();
        cx.notify();
    }

    fn byte_offset(text: &str, offset: usize) -> usize {
        let mut utf8 = 0;
        let mut utf16 = 0;
        for ch in text.chars() {
            if utf16 >= offset {
                break;
            }
            utf16 += ch.len_utf16();
            utf8 += ch.len_utf8();
        }
        utf8
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16 = 0;
        let mut utf8 = 0;
        for ch in self.content.chars() {
            if utf8 >= offset {
                break;
            }
            utf8 += ch.len_utf8();
            utf16 += ch.len_utf16();
        }
        utf16
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        Self::byte_offset(&self.content, range.start)..Self::byte_offset(&self.content, range.end)
    }
}

impl EntityInputHandler for AddressBar {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range_utf16);
        actual_range.replace(self.range_to_utf16(&range));
        Some(self.content[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selected_range),
            reversed: self.selection_reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked_range
            .as_ref()
            .map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.about_to_unmark();
        self.marked_range = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range| self.range_from_utf16(range))
            .or_else(|| self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());
        self.replace(range, new_text, Edit::Typed, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_utf16: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .as_ref()
            .map(|range| self.range_from_utf16(range))
            .or_else(|| self.marked_range.clone())
            .unwrap_or(self.selected_range.clone());
        self.about_to_compose(&range, new_text);
        self.content =
            (self.content[..range.start].to_owned() + new_text + &self.content[range.end..]).into();
        self.marked_range = if new_text.is_empty() {
            None
        } else {
            Some(range.start..range.start + new_text.len())
        };
        self.selected_range = new_selected_utf16
            .as_ref()
            .map(|selected| {
                let start = Self::byte_offset(new_text, selected.start);
                let end = Self::byte_offset(new_text, selected.end);
                start + range.start..end + range.start
            })
            .unwrap_or(range.start + new_text.len()..range.start + new_text.len());
        self.selection_reversed = false;
        self.moved();
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let range = self.range_from_utf16(&range_utf16);
        if self.multiline.is_some() {
            return self.range_bounds(range, bounds, window);
        }
        let line = self.last_layout.as_ref()?;
        let (start, end) = (self.drawn_offset(range.start), self.drawn_offset(range.end));
        Some(Bounds::from_corners(
            point(
                bounds.left() - self.slid + line.x_for_index(start),
                bounds.top(),
            ),
            point(
                bounds.left() - self.slid + line.x_for_index(end),
                bounds.bottom(),
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        window: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        if self.content.is_empty() {
            return Some(0);
        }
        if self.multiline.is_some() {
            return Some(self.offset_to_utf16(self.offset_under(point, window).0));
        }
        let origin = self.last_bounds?.origin;
        let line = self.last_layout.as_ref()?;
        if line.text != self.drawn() {
            return Some(0);
        }
        let utf8 = self.content_offset(line.index_for_x(point.x - origin.x + self.slid)?);
        Some(self.offset_to_utf16(utf8))
    }
}
