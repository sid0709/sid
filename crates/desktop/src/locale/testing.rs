//! For tests: draw something with Sid's screens in Korean (or English) on this thread alone, and
//! see which of Sid's words had no Korean.

use std::cell::{Cell, RefCell};

thread_local! {
    /// The language this thread's test asked for; none leaves it to the launch's choice.
    pub(super) static FORCED: Cell<Option<bool>> = const { Cell::new(None) };
    static MISSING: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// Korean was wanted for `english` and there is none.
pub(super) fn missing(english: &'static str) {
    // A text with no letter in it (an ellipsis, a unit, a number) has nothing to translate.
    if english.chars().any(|letter| letter.is_ascii_alphabetic()) {
        MISSING.with(|words| {
            let mut words = words.borrow_mut();
            if !words.contains(&english) {
                words.push(english);
            }
        });
    }
}

/// What `draw` makes with Sid's screens in Korean (`korean`) or in English, and the words it had no
/// Korean for.
pub(crate) fn drawn_in<R>(korean: bool, draw: impl FnOnce() -> R) -> (R, Vec<&'static str>) {
    struct Restore(Option<bool>);
    impl Drop for Restore {
        fn drop(&mut self) {
            FORCED.with(|forced| forced.set(self.0));
        }
    }
    let _restore = Restore(FORCED.with(|forced| forced.replace(Some(korean))));
    MISSING.with(|words| words.borrow_mut().clear());
    let drawn = draw();
    let words = MISSING.with(|words| std::mem::take(&mut *words.borrow_mut()));
    (drawn, words)
}
