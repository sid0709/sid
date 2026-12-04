mod editing;
mod element;
mod ime;

use gpui::{
    App, Bounds, Context, FocusHandle, Focusable, Pixels, ShapedLine, SharedString, actions,
};
use std::ops::Range;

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
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    selecting: bool,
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
            selected_range: end..end,
            selection_reversed: false,
            marked_range: None,
            last_layout: None,
            last_bounds: None,
            selecting: false,
        }
    }

    pub(crate) fn has_selection(&self) -> bool {
        !self.selected_range.is_empty()
    }

    pub fn text(&self) -> &str {
        self.content.as_ref()
    }

    pub fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.content = text.into();
        let end = self.content.len();
        self.selected_range = end..end;
        self.selection_reversed = false;
        self.marked_range = None;
        cx.notify();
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
