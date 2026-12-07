use std::ops::Range;

use gpui::{Context, KeyBinding, Window, actions};

use super::super::{Backspace, Delete, Left, Right};
use super::{
    AddressBar, Edit,
    rows::{self, Row},
};

actions!(field, [Undo, Redo]);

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

/// What a motion does to a selection that it takes along.
#[derive(Clone, Copy, PartialEq)]
enum Pull {
    /// The end that moves goes where the motion leads.
    Moves,
    /// It goes there too, though no further than the end that stays.
    Stops,
    /// The selection grows that way to there, from whichever of its ends lies that way, and never
    /// gives any of itself up.
    Grows,
}

/// The selection once a motion that leads to `to` has taken it along, and whether it is its
/// start that moved. `reversed` says the same of what moved it before, and `back` the way the
/// motion goes.
fn pulled(
    pull: Pull,
    selected: &Range<usize>,
    reversed: bool,
    back: bool,
    to: usize,
) -> (Range<usize>, bool) {
    if pull == Pull::Grows {
        let grown = if back {
            to.min(selected.start)..selected.end
        } else {
            selected.start..to.max(selected.end)
        };
        return (grown, back);
    }
    let (moving, stays) = if reversed {
        (selected.start, selected.end)
    } else {
        (selected.end, selected.start)
    };
    let to = match pull {
        Pull::Stops if moving < stays => to.min(stays),
        Pull::Stops if moving > stays => to.max(stays),
        _ => to,
    };
    (to.min(stays)..to.max(stays), to < stays)
}

impl Motion {
    fn pull(self) -> Pull {
        match self {
            Self::Up | Self::Down => Pull::Moves,
            Self::WordBack | Self::WordForward | Self::ParagraphBack | Self::ParagraphForward => {
                Pull::Stops
            }
            Self::RowStart
            | Self::RowEnd
            | Self::ParagraphStart
            | Self::ParagraphEnd
            | Self::TextStart
            | Self::TextEnd => Pull::Grows,
        }
    }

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
            KeyBinding::new("cmd-z", Undo, field),
            KeyBinding::new("cmd-shift-z", Redo, field),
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
            KeyBinding::new("ctrl-z", Undo, field),
            KeyBinding::new("ctrl-shift-z", Redo, field),
            KeyBinding::new("ctrl-y", Redo, field),
        ]);
    }
    bindings
}

/// Where a motion leads.
struct Place {
    offset: usize,
    upstream: bool,
    column: Option<f32>,
}

impl Place {
    /// A place the caret holds nothing of.
    fn at(offset: usize) -> Self {
        Self {
            offset,
            upstream: false,
            column: None,
        }
    }
}

impl AddressBar {
    fn destination(&self, motion: Motion, from: usize, window: &Window) -> Option<Place> {
        let field = self.multiline.as_ref()?;
        let text = self.content.as_ref();
        let at = |offset| Some(Place::at(offset));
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

    pub(super) fn go(&mut self, action: &Go, window: &mut Window, cx: &mut Context<Self>) {
        if action.extend {
            self.take_along(action.motion, window, cx);
            return;
        }
        // Without Shift, a motion leaves a selection from the side that lies its way.
        let from = if self.selected_range.is_empty() {
            self.cursor_offset()
        } else if action.motion.goes_back() {
            self.selected_range.start
        } else {
            self.selected_range.end
        };
        let Some(place) = self.destination(action.motion, from, window) else {
            return;
        };
        self.move_to(place.offset, cx);
        self.stand(&place);
    }

    /// Takes the selection along with a motion, as Shift does.
    fn take_along(&mut self, motion: Motion, window: &Window, cx: &mut Context<Self>) {
        let (pull, back) = (motion.pull(), motion.goes_back());
        self.lead(back);
        let selected = self.selected_range.clone();
        let from = if pull == Pull::Grows && !selected.is_empty() {
            // The side the motion goes from is told by the letter there: past the last one may
            // already be the next row.
            if let Some(field) = &mut self.multiline {
                field.upstream = false;
            }
            if back {
                selected.start
            } else {
                self.previous_boundary(selected.end)
            }
        } else {
            self.cursor_offset()
        };
        let place = if motion == Motion::ParagraphForward {
            // With Shift this one goes on to where the next line of the text starts.
            Some(Place::at(rows::next_paragraph(&self.content, from)))
        } else {
            self.destination(motion, from, window)
        };
        let Some(mut place) = place else {
            return;
        };
        let (selected, reversed) = pulled(
            pull,
            &self.selected_range,
            self.selection_reversed,
            back,
            place.offset,
        );
        // The caret ends a wrapped row only if it is the row's end that it stands at.
        let caret = if reversed {
            selected.start
        } else {
            selected.end
        };
        place.upstream &= caret == place.offset;
        self.selected_range = selected;
        self.selection_reversed = reversed;
        self.moved();
        self.hold();
        self.stand(&place);
        cx.notify();
    }

    /// The caret stands as the motion that took it somewhere leaves it.
    fn stand(&mut self, place: &Place) {
        if let Some(field) = &mut self.multiline {
            field.upstream = place.upstream;
            field.column = place.column;
        }
    }

    pub(super) fn undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        self.step_through(false, cx);
    }

    pub(super) fn redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        self.step_through(true, cx);
    }

    pub(super) fn erase(&mut self, action: &Erase, window: &mut Window, cx: &mut Context<Self>) {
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
        self.put("", Edit::Alone, cx);
    }

    pub(super) fn insert(&mut self, action: &Insert, _: &mut Window, cx: &mut Context<Self>) {
        // A key that comes while an input method still composes is the input method's.
        if self.marked_range.is_none() {
            self.put(action.text, Edit::Typed, cx);
        }
    }

    pub(super) fn scroll_to_edge(
        &mut self,
        action: &ScrollToEdge,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let edge = if action.last { f32::MAX } else { 0. };
        self.scroll_rows(|_| edge, window, cx);
    }
}

#[cfg(test)]
mod tests;
