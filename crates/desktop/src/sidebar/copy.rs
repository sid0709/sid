//! Copying the conversation with a button: an answer of Sid's, or a message of the person's own,
//! goes to the clipboard whole, with no need to select its words first.
//!
//! Selecting words with the pointer (`words.rs`) is for part of a message; this is for the whole
//! of it, and for a person who does not know that the words can be selected.

use std::time::{Duration, Instant};

use design_tokens::Tokens;
use gpui::{App, ClipboardItem, Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use crate::{
    chrome::KeepsPress,
    icons::icon,
    lively::{ACCENT, Palette},
    locale::t,
    window::BrowserWindow,
};

use super::{Entry, Sidebar};

/// How long a button says that its words were copied.
const SHOWN: Duration = Duration::from_millis(1800);

/// What a copy button took the words of.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Subject {
    /// A message of the chat on screen, by its place in it.
    Entry(usize),
    /// What was first asked in an earlier chat of the list, by its place in the list.
    Chat(usize),
}

/// What was last copied, and when.
pub(super) struct Copied {
    subject: Subject,
    at: Instant,
}

impl Entry {
    /// The words a copy button of this entry takes: the person's message, or the agent's answer.
    pub(super) fn copyable(&self) -> Option<&str> {
        match self {
            Self::User(text) | Self::Reply(text) => Some(text),
            Self::Draft(draft) => Some(draft.answer()),
            _ => None,
        }
    }
}

impl Sidebar {
    fn said_copied(&self, subject: Subject) -> bool {
        self.copied
            .as_ref()
            .is_some_and(|copied| copied.subject == subject && copied.at.elapsed() < SHOWN)
    }

    /// Whether the button of entry `index` says that its words were copied.
    pub(super) fn copied(&self, index: usize) -> bool {
        self.said_copied(Subject::Entry(index))
    }

    /// Whether the button of chat `index` of the list says that its words were copied.
    pub(super) fn copied_chat(&self, index: usize) -> bool {
        self.said_copied(Subject::Chat(index))
    }

    /// Puts `text` on the clipboard, and says so on the button of `subject`.
    fn put_on_clipboard(&mut self, subject: Subject, text: &str, cx: &mut App) -> bool {
        if text.is_empty() {
            return false;
        }
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        self.copied = Some(Copied {
            subject,
            at: Instant::now(),
        });
        true
    }

    /// Puts the words of entry `index` on the clipboard. Whether there were any.
    pub(super) fn copy_entry(&mut self, index: usize, cx: &mut App) -> bool {
        let Some(text) = self
            .transcript
            .get(index)
            .and_then(Entry::copyable)
            .map(str::to_owned)
        else {
            return false;
        };
        self.put_on_clipboard(Subject::Entry(index), &text, cx)
    }

    /// Puts what was first asked in chat `index` of the list on the clipboard, whole.
    pub(super) fn copy_chat_input(&mut self, index: usize, cx: &mut App) -> bool {
        let Some(text) = self.history.get(index).map(|chat| chat.first.clone()) else {
            return false;
        };
        self.put_on_clipboard(Subject::Chat(index), &text, cx)
    }

    /// Takes back the word that a copy was made once it has been said long enough. Whether the
    /// panel is to be drawn again for it.
    pub(super) fn expire_copied(&mut self) -> bool {
        let over = self
            .copied
            .as_ref()
            .is_some_and(|copied| copied.at.elapsed() >= SHOWN);
        if over {
            self.copied = None;
        }
        over
    }
}

/// The button under a message: a copy mark and its name, which become a check and "Copied" for a
/// moment once it is pressed.
pub(super) fn copy_button(
    index: usize,
    copied: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    let color = if copied { ACCENT } else { palette.subtle };
    div()
        .id(("sid-copy", index))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(4.))
        .h(px(24.))
        .px(px(8.))
        .rounded(px(8.))
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(color))
        .cursor_pointer()
        .hover(move |style| style.bg(tokens.hover_ghost))
        .child(icon(if copied { "check" } else { "copy" }, 12., color))
        .child(if copied { t("Copied") } else { t("Copy") })
        .keeps_press()
        .on_click(cx.listener(move |browser, _, _, cx| {
            if browser.sidebar.copy_entry(index, cx) {
                cx.notify();
            }
        }))
}

/// The mark at the end of a row of the list of earlier chats that copies what was first asked in
/// it; pressing it does not open the chat.
pub(super) fn copy_chat_button(
    index: usize,
    copied: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Stateful<Div> {
    let color = if copied { ACCENT } else { palette.muted };
    div()
        .id(("sid-old-copy", index))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(24.))
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |style| style.bg(Tokens::of(palette.dark).hover_ghost))
        .child(icon(if copied { "check" } else { "copy" }, 13., color))
        .keeps_press()
        .on_click(cx.listener(move |browser, _, _, cx| {
            // The row under the mark opens the chat: this press is not for it.
            cx.stop_propagation();
            if browser.sidebar.copy_chat_input(index, cx) {
                cx.notify();
            }
        }))
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{Modifiers, Render, TestAppContext, Window, point};

    use super::*;

    /// A row that a press opens, with a mark at its end that copies instead.
    struct Row {
        opened: Rc<Cell<u32>>,
        copied: Rc<Cell<u32>>,
    }

    impl Render for Row {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (opened, copied) = (self.opened.clone(), self.copied.clone());
            div()
                .id("row")
                .w(px(200.))
                .h(px(40.))
                .flex()
                .items_center()
                .justify_end()
                .on_click(move |_, _, _| opened.set(opened.get() + 1))
                .child(div().id("mark").size(px(24.)).on_click(move |_, _, cx| {
                    cx.stop_propagation();
                    copied.set(copied.get() + 1);
                }))
        }
    }

    #[test]
    fn the_mark_at_the_end_of_a_row_copies_without_opening_the_row() {
        let (opened, copied) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let mut app = TestAppContext::single();
        let (_, cx) = app.add_window_view({
            let (opened, copied) = (opened.clone(), copied.clone());
            move |_, _| Row { opened, copied }
        });
        // On the mark, which is the last 24 pixels of the row.
        cx.simulate_click(point(px(188.), px(20.)), Modifiers::none());
        assert_eq!(
            (opened.get(), copied.get()),
            (0, 1),
            "only the mark was pressed"
        );
        // On the row, away from the mark.
        cx.simulate_click(point(px(20.), px(20.)), Modifiers::none());
        assert_eq!(
            (opened.get(), copied.get()),
            (1, 1),
            "only the row was pressed"
        );
    }

    #[test]
    fn only_what_a_person_or_the_agent_said_has_a_copy_button() {
        assert_eq!(Entry::User("open it".into()).copyable(), Some("open it"));
        assert_eq!(Entry::Reply("done".into()).copyable(), Some("done"));
        assert_eq!(
            Entry::Activity("Looking at the tab".into()).copyable(),
            None
        );
        assert_eq!(Entry::Sources(vec![]).copyable(), None);
        assert_eq!(
            Entry::Took {
                millis: 1200,
                how: super::super::timer::How::Done,
                cost: 0.,
                stages: Vec::new(),
            }
            .copyable(),
            None
        );
    }
}
