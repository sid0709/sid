mod editing;
mod element;
mod ime;
mod multiline;
mod rows;

use gpui::{
    App, Bounds, Context, FocusHandle, Focusable, Pixels, ShapedLine, SharedString, actions,
};
use std::ops::Range;

pub(crate) use multiline::key_bindings as multiline_key_bindings;
use unicode_segmentation::UnicodeSegmentation;

/// What stands for each letter of a hidden text.
const DOT: &str = "•";

actions!(
    address,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        SelectAll,
        Home,
        End,
        ShowCharacterPalette,
        Paste,
        Cut,
        Copy,
        Submit,
        CancelEdit,
        SiteSearchShortcut,
        NextSuggestion,
        PreviousSuggestion,
    ]
);

pub struct AddressBar {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    /// How strong the placeholder is, of the text's own color.
    placeholder_strength: f32,
    /// What a field of many lines keeps besides. A field of one line has none.
    multiline: Option<multiline::Multiline>,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    selecting: bool,
    /// What is typed is hidden behind dots, as in a secure field.
    masked: bool,
}

impl AddressBar {
    pub fn new(cx: &mut Context<Self>, initial: impl Into<SharedString>) -> Self {
        Self::with_placeholder(cx, initial, "Search or enter address")
    }

    pub(crate) fn with_placeholder(
        cx: &mut Context<Self>,
        initial: impl Into<SharedString>,
        placeholder: impl Into<SharedString>,
    ) -> Self {
        let content = initial.into();
        let end = content.len();
        Self {
            focus_handle: cx.focus_handle(),
            content,
            placeholder: placeholder.into(),
            placeholder_strength: 0.65,
            multiline: None,
            selected_range: end..end,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            selecting: false,
            masked: false,
        }
    }

    pub(crate) fn placeholder_strength(mut self, strength: f32) -> Self {
        self.placeholder_strength = strength;
        self
    }

    /// A field of many lines, which grows to `most` of them and then scrolls.
    pub(crate) fn multiline(mut self, most: usize) -> Self {
        self.multiline = Some(multiline::Multiline::new(most));
        self
    }

    /// Whether an input method is still composing text in the field.
    pub(crate) fn is_composing(&self) -> bool {
        self.marked_range.is_some()
    }

    pub(crate) fn has_selection(&self) -> bool {
        !self.selected_range.is_empty()
    }

    pub fn text(&self) -> &str {
        self.content.as_ref()
    }

    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        if self.content != text
            && let Some(field) = &mut self.multiline
        {
            field.forget_changes();
        }
        self.content = text;
        let end = self.content.len();
        self.selected_range = end..end;
        self.selection_reversed = false;
        self.marked_range = None;
        self.moved();
        cx.notify();
    }

    /// Hides what is typed behind dots, and keeps it from being copied.
    pub(crate) fn set_masked(&mut self, masked: bool, cx: &mut Context<Self>) {
        if self.masked != masked {
            self.masked = masked;
            cx.notify();
        }
    }

    /// The text drawn for the content.
    fn drawn(&self) -> SharedString {
        if self.masked {
            DOT.repeat(self.content.graphemes(true).count()).into()
        } else {
            self.content.clone()
        }
    }

    /// Where an offset into the content lies in the text drawn for it.
    fn drawn_offset(&self, offset: usize) -> usize {
        if self.masked {
            self.content[..offset].graphemes(true).count() * DOT.len()
        } else {
            offset
        }
    }

    /// The offset into the content that an offset into the drawn text stands for.
    fn content_offset(&self, drawn: usize) -> usize {
        if !self.masked {
            return drawn;
        }
        self.content
            .grapheme_indices(true)
            .nth(drawn / DOT.len())
            .map_or(self.content.len(), |(offset, _)| offset)
    }

    pub(crate) fn set_placeholder(
        &mut self,
        placeholder: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        let placeholder = placeholder.into();
        if self.placeholder != placeholder {
            self.placeholder = placeholder;
            cx.notify();
        }
    }

    pub(crate) fn select_entire_address(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut Context<Self>,
    ) {
        self.select_all(&SelectAll, window, cx);
    }
}

impl Focusable for AddressBar {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
