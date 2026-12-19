mod element;
mod input;
mod lines;

use element::PromptElement;
use lines::Lines;
use std::ops::Range;

use gpui::{
    App, Bounds, ClipboardItem, Context, CursorStyle, Element, ElementId, ElementInputHandler,
    Entity, EntityInputHandler, FocusHandle, Focusable, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, KeyBinding, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PaintQuad, Pixels, Point, Render, SharedString, Style, Styled, TextRun, UTF16Selection,
    UnderlineStyle, Window, actions, div, fill, point, prelude::*, px, relative, size,
};
use unicode_segmentation::UnicodeSegmentation;

actions!(
    agent_prompt,
    [
        PromptBackspace,
        PromptDelete,
        PromptLeft,
        PromptRight,
        PromptSelectLeft,
        PromptSelectRight,
        PromptSelectAll,
        PromptHome,
        PromptEnd,
        PromptPaste,
        PromptCut,
        PromptCopy,
        PromptSubmit,
        PromptEscape,
        PromptNewline,
        PromptUp,
        PromptDown,
        PromptSelectUp,
        PromptSelectDown,
    ]
);

pub fn install_keymap(cx: &mut App) {
    let primary = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    let ctx = Some("AgentPrompt");
    cx.bind_keys([
        KeyBinding::new("backspace", PromptBackspace, ctx),
        KeyBinding::new("delete", PromptDelete, ctx),
        KeyBinding::new("left", PromptLeft, ctx),
        KeyBinding::new("right", PromptRight, ctx),
        KeyBinding::new("shift-left", PromptSelectLeft, ctx),
        KeyBinding::new("shift-right", PromptSelectRight, ctx),
        KeyBinding::new("home", PromptHome, ctx),
        KeyBinding::new("end", PromptEnd, ctx),
        KeyBinding::new(&format!("{primary}-a"), PromptSelectAll, ctx),
        KeyBinding::new(&format!("{primary}-c"), PromptCopy, ctx),
        KeyBinding::new(&format!("{primary}-x"), PromptCut, ctx),
        KeyBinding::new(&format!("{primary}-v"), PromptPaste, ctx),
        KeyBinding::new("enter", PromptSubmit, ctx),
        KeyBinding::new("escape", PromptEscape, ctx),
        // Return sends; Shift-Return (or Option-Return) breaks the line, as a chat app has it.
        KeyBinding::new("shift-enter", PromptNewline, ctx),
        KeyBinding::new("alt-enter", PromptNewline, ctx),
        KeyBinding::new("up", PromptUp, ctx),
        KeyBinding::new("down", PromptDown, ctx),
        KeyBinding::new("shift-up", PromptSelectUp, ctx),
        KeyBinding::new("shift-down", PromptSelectDown, ctx),
    ]);
}

/// What stands for each letter of a hidden text.
const DOT: &str = "•";

pub(crate) struct AgentPrompt {
    focus_handle: FocusHandle,
    content: SharedString,
    placeholder: SharedString,
    selected_range: Range<usize>,
    selection_reversed: bool,
    marked_range: Option<Range<usize>>,
    last_lines: Option<Lines>,
    last_bounds: Option<Bounds<Pixels>>,
    /// How far the text is drawn up, to keep the cursor's row in sight when the text is taller than the field.
    scroll: Pixels,
    /// Where Up and Down began on their row, and the offset they left the cursor at: anything else that moves the
    /// cursor makes them begin afresh.
    row_goal: Option<(Pixels, usize)>,
    selecting: bool,
    /// What is typed is hidden behind dots, as in a secure field.
    masked: bool,
    /// The field takes several lines and grows with them, up to `element::MOST_ROWS`; else it keeps to one row.
    multiline: bool,
    pub(crate) accent: Hsla,
    pub(crate) placeholder_color: Hsla,
    /// What the selected text lies on.
    pub(crate) selection_color: Hsla,
}

impl AgentPrompt {
    pub(crate) fn new(cx: &mut Context<Self>, placeholder: impl Into<SharedString>) -> Self {
        Self {
            focus_handle: cx.focus_handle(),
            content: SharedString::default(),
            placeholder: placeholder.into(),
            selected_range: 0..0,
            selection_reversed: false,
            marked_range: None,
            last_lines: None,
            last_bounds: None,
            scroll: px(0.),
            row_goal: None,
            selecting: false,
            masked: false,
            multiline: false,
            accent: gpui::rgb(0x15110C).into(),
            placeholder_color: gpui::rgb(0x6A7785).into(),
            selection_color: gpui::rgba(0x0171E31F).into(),
        }
    }

    /// A field of several lines, as a chat's composer is.
    pub(crate) fn multiline(mut self) -> Self {
        self.multiline = true;
        self
    }

    pub(crate) fn text(&self) -> &str {
        self.content.as_ref()
    }

    pub(crate) fn set_text(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.content = text.into();
        let end = self.content.len();
        self.selected_range = end..end;
        self.selection_reversed = false;
        self.marked_range = None;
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

    pub(crate) fn set_colors(&mut self, accent: Hsla, placeholder_color: Hsla, selection: Hsla) {
        self.accent = accent;
        self.placeholder_color = placeholder_color;
        self.selection_color = selection;
    }

    fn cursor_offset(&self) -> usize {
        if self.selection_reversed {
            self.selected_range.start
        } else {
            self.selected_range.end
        }
    }

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.selected_range = offset..offset;
        self.selection_reversed = false;
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.selection_reversed {
            self.selected_range.start = offset;
        } else {
            self.selected_range.end = offset;
        }
        if self.selected_range.end < self.selected_range.start {
            self.selection_reversed = !self.selection_reversed;
            self.selected_range = self.selected_range.end..self.selected_range.start;
        }
        cx.notify();
    }

    fn previous_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .rev()
            .find_map(|(idx, _)| (idx < offset).then_some(idx))
            .unwrap_or(0)
    }

    fn next_boundary(&self, offset: usize) -> usize {
        self.content
            .grapheme_indices(true)
            .find_map(|(idx, _)| (idx > offset).then_some(idx))
            .unwrap_or(self.content.len())
    }

    fn index_for_mouse_position(&self, position: Point<Pixels>) -> usize {
        if self.content.is_empty() {
            return 0;
        }
        let (Some(bounds), Some(lines)) = (self.last_bounds.as_ref(), self.last_lines.as_ref())
        else {
            return 0;
        };
        self.content_offset(lines.offset(point(
            position.x - bounds.left(),
            position.y - bounds.top() + self.scroll,
        )))
    }

    fn offset_from_utf16(&self, offset: usize) -> usize {
        let mut utf8_offset = 0;
        let mut utf16_count = 0;
        for ch in self.content.chars() {
            if utf16_count >= offset {
                break;
            }
            utf16_count += ch.len_utf16();
            utf8_offset += ch.len_utf8();
        }
        utf8_offset
    }

    fn offset_to_utf16(&self, offset: usize) -> usize {
        let mut utf16_offset = 0;
        let mut utf8_count = 0;
        for ch in self.content.chars() {
            if utf8_count >= offset {
                break;
            }
            utf8_count += ch.len_utf8();
            utf16_offset += ch.len_utf16();
        }
        utf16_offset
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_to_utf16(range.start)..self.offset_to_utf16(range.end)
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        self.offset_from_utf16(range.start)..self.offset_from_utf16(range.end)
    }

    fn backspace(&mut self, _: &PromptBackspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.previous_boundary(self.cursor_offset()), cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn delete(&mut self, _: &PromptDelete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.select_to(self.next_boundary(self.cursor_offset()), cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn left(&mut self, _: &PromptLeft, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.previous_boundary(self.cursor_offset()), cx);
        } else {
            self.move_to(self.selected_range.start, cx);
        }
    }

    fn right(&mut self, _: &PromptRight, _: &mut Window, cx: &mut Context<Self>) {
        if self.selected_range.is_empty() {
            self.move_to(self.next_boundary(self.cursor_offset()), cx);
        } else {
            self.move_to(self.selected_range.end, cx);
        }
    }

    fn select_left(&mut self, _: &PromptSelectLeft, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.previous_boundary(self.cursor_offset()), cx);
    }

    fn select_right(&mut self, _: &PromptSelectRight, _: &mut Window, cx: &mut Context<Self>) {
        self.select_to(self.next_boundary(self.cursor_offset()), cx);
    }

    fn select_all(&mut self, _: &PromptSelectAll, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
        self.select_to(self.content.len(), cx);
    }

    fn home(&mut self, _: &PromptHome, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(0, cx);
    }

    fn end(&mut self, _: &PromptEnd, _: &mut Window, cx: &mut Context<Self>) {
        self.move_to(self.content.len(), cx);
    }

    fn paste(&mut self, _: &PromptPaste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            let text = if self.multiline {
                text.replace("\r\n", "\n").replace('\r', "\n")
            } else {
                text.replace(['\r', '\n'], " ")
            };
            self.replace_text_in_range(None, &text, window, cx);
        }
    }

    fn copy(&mut self, _: &PromptCopy, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() && !self.masked {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
        }
    }

    fn cut(&mut self, _: &PromptCut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected_range.is_empty() && !self.masked {
            cx.write_to_clipboard(ClipboardItem::new_string(
                self.content[self.selected_range.clone()].to_string(),
            ));
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selecting = true;
        window.focus(&self.focus_handle);
        let idx = self.index_for_mouse_position(event.position);
        if event.modifiers.shift {
            self.select_to(idx, cx);
        } else if event.click_count >= 2 {
            self.move_to(0, cx);
            self.select_to(self.content.len(), cx);
        } else {
            self.move_to(idx, cx);
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, _: &mut Context<Self>) {
        self.selecting = false;
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.selecting {
            self.select_to(self.index_for_mouse_position(event.position), cx);
        }
    }
}

impl Focusable for AgentPrompt {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AgentPrompt {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .key_context("AgentPrompt")
            .track_focus(&self.focus_handle)
            .cursor(CursorStyle::IBeam)
            .on_action(cx.listener(Self::backspace))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::left))
            .on_action(cx.listener(Self::right))
            .on_action(cx.listener(Self::select_left))
            .on_action(cx.listener(Self::select_right))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::home))
            .on_action(cx.listener(Self::end))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::newline))
            .on_action(cx.listener(Self::up))
            .on_action(cx.listener(Self::down))
            .on_action(cx.listener(Self::select_up))
            .on_action(cx.listener(Self::select_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_up_out(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .min_h(px(32.0))
            .items_center()
            .child(PromptElement { input: cx.entity() })
    }
}
