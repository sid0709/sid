//! What has been done to the text of a field of many lines, to be taken back and done again.
//! Changes make steps as they do in the system's text view: typing is one step for as long as it
//! goes on from where it left off, Backspace goes with the step it takes from, and a paste, a cut
//! or a word erased stands as a step of its own.

use std::ops::Range;

/// How a change to the text came about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::address_bar) enum Edit {
    /// Typed or composed, over a selection or at the caret.
    Typed,
    /// One letter erased back from the caret.
    Backspaced,
    /// Anything else: a paste, a cut, or a deletion forward or of a word or more.
    Alone,
}

/// One step: at `at` in the text, `before` gave way to `after`.
struct Step {
    at: usize,
    before: String,
    after: String,
}

#[derive(Default)]
pub(super) struct History {
    done: Vec<Step>,
    undone: Vec<Step>,
    /// The last step done may still grow.
    open: bool,
    /// While an input method composes: where it started, and what stood there before.
    composing: Option<(usize, String)>,
}

impl History {
    /// `range` of `text` is about to give way to `new`. `marked` is what an input method has been
    /// composing in the text.
    pub(super) fn change(
        &mut self,
        text: &str,
        range: &Range<usize>,
        marked: Option<&Range<usize>>,
        new: &str,
        edit: Edit,
    ) {
        match (self.composing.take(), marked) {
            // The input method is done: one step from what stood there before it began.
            (Some(composing), Some(marked)) => {
                let (at, before, after) = taken_in(text, composing, marked, range, new);
                self.note(at, &before, &after, Edit::Typed);
            }
            _ => self.note(range.start, &text[range.clone()], new, edit),
        }
    }

    /// `range` of `text` is about to give way to `new`, which an input method goes on composing.
    pub(super) fn compose(
        &mut self,
        text: &str,
        range: &Range<usize>,
        marked: Option<&Range<usize>>,
        new: &str,
    ) {
        // With nothing left to compose, the input method has given up.
        if new.is_empty() {
            self.change(text, range, marked, new, Edit::Typed);
            return;
        }
        self.composing = Some(match (self.composing.take(), marked) {
            (Some(composing), Some(marked)) => {
                let (at, before, _) = taken_in(text, composing, marked, range, new);
                (at, before)
            }
            _ => (range.start, text[range.clone()].to_owned()),
        });
    }

    /// What an input method composed stays in the text as it is.
    pub(super) fn composed(&mut self, text: &str, marked: Option<&Range<usize>>) {
        if let (Some((at, before)), Some(marked)) = (self.composing.take(), marked) {
            self.note(at, &before, &text[at..marked.end], Edit::Typed);
        }
    }

    fn note(&mut self, at: usize, before: &str, after: &str, edit: Edit) {
        // What changes nothing is no step, and leaves the last one as it is.
        if before.is_empty() && after.is_empty() {
            return;
        }
        self.undone.clear();
        let open = std::mem::replace(&mut self.open, edit != Edit::Alone);
        if let Some(last) = self.done.last_mut().filter(|_| open) {
            let end = last.at + last.after.len();
            match edit {
                // Typed where the step ends, it goes on.
                Edit::Typed if before.is_empty() && at == end => {
                    last.after.push_str(after);
                    return;
                }
                // Erased from where the step ends: it gives up what it put there, and past that
                // takes in what stood before it.
                Edit::Backspaced if at + before.len() == end => {
                    let older = before.len().saturating_sub(last.after.len());
                    last.after
                        .truncate(last.after.len().saturating_sub(before.len()));
                    if older > 0 {
                        last.before.insert_str(0, &before[..older]);
                        last.at = at;
                    }
                    return;
                }
                _ => {}
            }
        }
        self.done.push(Step {
            at,
            before: before.to_owned(),
            after: after.to_owned(),
        });
    }

    /// Takes the last step back: the text as it was before it, with what returned to it to be
    /// selected.
    pub(super) fn undo(&mut self, text: &str) -> Option<(String, Range<usize>)> {
        self.open = false;
        let step = self.done.pop()?;
        let text = swapped(text, step.at, &step.after, &step.before);
        let returned = step.at..step.at + step.before.len();
        self.undone.push(step);
        Some((text, returned))
    }

    /// Does the last step taken back again: the text after it, with the caret where it ends.
    pub(super) fn redo(&mut self, text: &str) -> Option<(String, Range<usize>)> {
        self.open = false;
        let step = self.undone.pop()?;
        let text = swapped(text, step.at, &step.before, &step.after);
        let end = step.at + step.after.len();
        self.done.push(step);
        Some((text, end..end))
    }

    /// The text was given whole from elsewhere: nothing in it can be taken back.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

/// A composition that is about to have `range` of `text` give way to `new`: where it then starts,
/// what it has taken the place of, and what then stands there.
fn taken_in(
    text: &str,
    (at, before): (usize, String),
    marked: &Range<usize>,
    range: &Range<usize>,
    new: &str,
) -> (usize, String, String) {
    let start = at.min(range.start);
    let end = marked.end.max(range.end);
    let before = [&text[start..at], &before, &text[marked.end..end]].concat();
    let after = [&text[start..range.start], new, &text[range.end..end]].concat();
    (start, before, after)
}

fn swapped(text: &str, at: usize, old: &str, new: &str) -> String {
    [&text[..at], new, &text[at + old.len()..]].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A field's text, selection and composition, changed as the field changes them. What each
    /// case expects is what the system's text view does with the same keys.
    #[derive(Default)]
    struct Field {
        text: String,
        selected: Range<usize>,
        marked: Option<Range<usize>>,
        history: History,
    }

    impl Field {
        fn holding(text: &str) -> Self {
            Self {
                text: text.into(),
                selected: text.len()..text.len(),
                ..Self::default()
            }
        }

        fn target(&self) -> Range<usize> {
            self.marked.clone().unwrap_or(self.selected.clone())
        }

        fn swap(&mut self, range: Range<usize>, new: &str) {
            let end = range.start + new.len();
            self.text.replace_range(range, new);
            self.selected = end..end;
        }

        fn put(&mut self, range: Range<usize>, new: &str, edit: Edit) {
            self.history
                .change(&self.text, &range, self.marked.as_ref(), new, edit);
            self.marked = None;
            self.swap(range, new);
        }

        fn types(&mut self, new: &str) {
            for letter in new.chars() {
                self.put(self.target(), &letter.to_string(), Edit::Typed);
            }
        }

        fn backspace(&mut self) {
            if !self.selected.is_empty() {
                return self.put(self.selected.clone(), "", Edit::Typed);
            }
            let end = self.selected.start;
            let start = self.text[..end]
                .char_indices()
                .next_back()
                .map_or(0, |(at, _)| at);
            self.put(start..end, "", Edit::Backspaced);
        }

        fn delete(&mut self) {
            let mut range = self.selected.clone();
            if range.is_empty() {
                range.end += self.text[range.end..]
                    .chars()
                    .next()
                    .map_or(0, char::len_utf8);
            }
            self.put(range, "", Edit::Alone);
        }

        fn paste(&mut self, new: &str) {
            self.put(self.target(), new, Edit::Alone);
        }

        fn select(&mut self, range: Range<usize>) {
            self.selected = range;
        }

        fn compose(&mut self, new: &str) {
            let range = self.target();
            self.history
                .compose(&self.text, &range, self.marked.as_ref(), new);
            self.marked = (!new.is_empty()).then(|| range.start..range.start + new.len());
            self.swap(range, new);
        }

        fn keep_composed(&mut self) {
            self.history.composed(&self.text, self.marked.as_ref());
            self.marked = None;
        }

        fn undo(&mut self) -> Option<(&str, Range<usize>)> {
            let (text, selected) = self.history.undo(&self.text)?;
            (self.text, self.selected) = (text, selected);
            Some((&self.text, self.selected.clone()))
        }

        fn redo(&mut self) -> Option<(&str, Range<usize>)> {
            let (text, selected) = self.history.redo(&self.text)?;
            (self.text, self.selected) = (text, selected);
            Some((&self.text, self.selected.clone()))
        }
    }

    #[test]
    fn typing_is_one_step_while_it_goes_on_from_where_it_left_off() {
        let mut field = Field::default();
        field.types("hello");
        field.select(4..4);
        field.select(5..5);
        field.types(" there\nyou");
        assert_eq!(field.undo(), Some(("", 0..0)));
        assert_eq!(field.undo(), None);
        assert_eq!(field.redo(), Some(("hello there\nyou", 15..15)));
        assert_eq!(field.redo(), None);
    }

    #[test]
    fn typing_elsewhere_is_a_new_step() {
        let mut field = Field::default();
        field.types("hello");
        field.select(4..4);
        field.types("X");
        assert_eq!(field.undo(), Some(("hello", 4..4)));
        assert_eq!(field.undo(), Some(("", 0..0)));
    }

    #[test]
    fn backspace_goes_with_the_step_it_takes_from() {
        let mut field = Field::default();
        field.types("hello");
        field.backspace();
        field.backspace();
        field.types("p");
        assert_eq!(field.text, "help");
        assert_eq!(field.undo(), Some(("", 0..0)));

        // Past what was typed, it takes in what stood there before.
        let mut field = Field::holding("abc");
        field.types("de");
        (0..3).for_each(|_| field.backspace());
        assert_eq!(field.undo(), Some(("abc", 2..3)));
        assert_eq!(field.undo(), None);
        assert_eq!(field.redo(), Some(("ab", 2..2)));

        // Not from where the step ends, it is a step of its own.
        let mut field = Field::default();
        field.types("hello");
        field.select(3..3);
        field.backspace();
        assert_eq!(field.undo(), Some(("hello", 2..3)));
        assert_eq!(field.undo(), Some(("", 0..0)));
    }

    #[test]
    fn typing_over_a_selection_starts_a_step_which_goes_on() {
        let mut field = Field::default();
        field.types("hello world");
        field.select(6..11);
        field.types("xy");
        assert_eq!(field.undo(), Some(("hello world", 6..11)));
        assert_eq!(field.undo(), Some(("", 0..0)));

        let mut field = Field::holding("hello world");
        field.select(6..9);
        field.backspace();
        field.backspace();
        assert_eq!(field.text, "hellold");
        assert_eq!(field.undo(), Some(("hello world", 5..9)));
        assert_eq!(field.undo(), None);
    }

    #[test]
    fn a_paste_or_a_deletion_forward_stands_alone() {
        let mut field = Field::default();
        field.types("abc");
        field.paste("XYZ");
        field.types("d");
        assert_eq!(field.undo(), Some(("abcXYZ", 6..6)));
        assert_eq!(field.undo(), Some(("abc", 3..3)));
        assert_eq!(field.undo(), Some(("", 0..0)));

        let mut field = Field::holding("hello");
        field.select(0..0);
        field.delete();
        field.delete();
        assert_eq!(field.undo(), Some(("ello", 0..1)));
        assert_eq!(field.redo(), Some(("llo", 0..0)));

        // A key with nothing to erase breaks no run of typing.
        let mut field = Field::default();
        field.types("one");
        field.backspace();
        field.delete();
        field.types("x");
        assert_eq!(field.undo(), Some(("", 0..0)));
    }

    #[test]
    fn a_new_change_forgets_what_was_taken_back() {
        let mut field = Field::default();
        field.types("abc");
        field.undo();
        field.types("d");
        assert_eq!(field.redo(), None);
        assert_eq!(field.undo(), Some(("", 0..0)));

        let mut field = Field::default();
        field.types("ab");
        field.undo();
        field.redo();
        field.types("c");
        assert_eq!(field.undo(), Some(("ab", 2..2)));
        field.history.clear();
        assert_eq!(field.undo(), None);
    }

    #[test]
    fn what_an_input_method_composes_is_typed_once_it_is_done() {
        let mut field = Field::default();
        field.types("a");
        field.compose("ㅎ");
        field.compose("하");
        field.put(field.target(), "한", Edit::Typed);
        field.compose("ㄱ");
        field.keep_composed();
        field.types("b");
        assert_eq!(field.text, "a한ㄱb");
        assert_eq!(field.undo(), Some(("", 0..0)));

        let mut field = Field::holding("hello world");
        field.select(6..11);
        field.compose("ㅎ");
        field.put(field.target(), "한", Edit::Typed);
        assert_eq!(field.undo(), Some(("hello world", 6..11)));
        assert_eq!(field.redo(), Some(("hello 한", 9..9)));

        // Given up, it leaves the selection it took the place of to be taken back, or nothing.
        let mut field = Field::holding("hello world");
        field.select(6..11);
        field.compose("ㅎ");
        field.compose("");
        assert_eq!(field.undo(), Some(("hello world", 6..11)));
        assert_eq!(field.undo(), None);

        let mut field = Field::default();
        field.types("a");
        field.compose("ㅎ");
        field.compose("");
        assert_eq!(field.undo(), Some(("", 0..0)));
    }
}
