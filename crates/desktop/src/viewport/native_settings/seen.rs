//! What a search over Settings does to its rows, without the sections knowing of it: while a
//! section is drawn to be searched, each row it makes says what it says (`collecting`); while a
//! section a search led to is drawn, the rows with the words searched for are lit, and the first
//! of them scrolls the page to itself (`lighting`). Rows are made in one place, `parts::row`, which
//! reports to this.

use std::cell::RefCell;

use design_ui::Reveal;
use gpui::{AnyElement, ScrollHandle, SharedString, prelude::*};

/// What a row says: its label and, under it, its detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Said {
    pub label: SharedString,
    pub detail: Option<SharedString>,
}

impl Said {
    /// Whether the words are all in what the row says, in any case.
    pub(super) fn has_all(&self, words: &[String]) -> bool {
        let said = match &self.detail {
            Some(detail) => format!("{} {detail}", self.label),
            None => self.label.to_string(),
        }
        .to_lowercase();
        words.iter().all(|word| said.contains(word.as_str()))
    }
}

/// The rows a search led to, and the page that is scrolled to the first of them.
struct Lighting {
    words: Vec<String>,
    scroll: ScrollHandle,
    /// Names what was searched for, so that looking for something else scrolls again.
    key: SharedString,
    revealed: bool,
}

thread_local! {
    static COLLECTED: RefCell<Option<Vec<Said>>> = const { RefCell::new(None) };
    static LIGHTING: RefCell<Option<Lighting>> = const { RefCell::new(None) };
}

/// Draws with `draw`, and gives what the rows it made say, in the order they were made. The
/// elements it made are not drawn: they are given up.
pub(super) fn collecting<R>(draw: impl FnOnce() -> R) -> (R, Vec<Said>) {
    let before = COLLECTED.with(|collected| collected.replace(Some(Vec::new())));
    let made = draw();
    let said = COLLECTED
        .with(|collected| collected.replace(before))
        .unwrap_or_default();
    (made, said)
}

/// Draws with `draw`, the rows with all of `words` lit and the page `scroll` follows scrolled to
/// the first of them; `key` names this search.
pub(super) fn lighting<R>(
    words: Vec<String>,
    (scroll, key): (&ScrollHandle, SharedString),
    draw: impl FnOnce() -> R,
) -> R {
    if words.is_empty() {
        return draw();
    }
    let lighting = Lighting {
        words,
        scroll: scroll.clone(),
        key,
        revealed: false,
    };
    let before = LIGHTING.with(|current| current.replace(Some(lighting)));
    let made = draw();
    LIGHTING.with(|current| current.replace(before));
    made
}

/// Whether a row is lit by the search that led here.
enum Lit {
    No,
    Yes,
    /// The first such row, which scrolls the page to itself.
    First(ScrollHandle, SharedString),
}

/// Whether a row that says `said` is lit now.
fn lit_for(said: &Said) -> Lit {
    LIGHTING.with(|current| {
        let mut current = current.borrow_mut();
        let Some(lighting) = current.as_mut() else {
            return Lit::No;
        };
        if said.label.is_empty() || !said.has_all(&lighting.words) {
            return Lit::No;
        }
        if std::mem::replace(&mut lighting.revealed, true) {
            Lit::Yes
        } else {
            Lit::First(lighting.scroll.clone(), lighting.key.clone())
        }
    })
}

/// A row made with `said`: reported to the search that collects, and lit and scrolled to when it
/// has the words a search led here for. `shown` makes the row, lit or not.
pub(super) fn seen(said: Said, shown: impl FnOnce(bool) -> AnyElement) -> AnyElement {
    if !said.label.is_empty() {
        COLLECTED.with(|collected| {
            if let Some(collected) = collected.borrow_mut().as_mut() {
                collected.push(said.clone());
            }
        });
    }
    match lit_for(&said) {
        Lit::No => shown(false),
        Lit::Yes => shown(true),
        Lit::First(scroll, key) => Reveal::new(
            SharedString::from(format!("reveal-{key}")),
            &scroll,
            shown(true),
        )
        .into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use design_tokens::{LIGHT, text};
    use gpui::ScrollHandle;

    use super::{Lit, Said, collecting, lighting, lit_for};
    use crate::viewport::native_settings::parts::row;

    fn said(label: &str, detail: Option<&str>) -> Said {
        Said {
            label: label.to_owned().into(),
            detail: detail.map(|detail| detail.to_owned().into()),
        }
    }

    #[test]
    fn a_row_has_the_words_in_what_it_says_in_any_case() {
        let row = said(
            "Ask where to save each file",
            Some("Choose the destination."),
        );
        assert!(row.has_all(&["where".into(), "DESTINATION".to_lowercase()]));
        assert!(!row.has_all(&["where".into(), "gestures".into()]));
        assert!(row.has_all(&[]));
    }

    #[test]
    fn the_rows_a_section_makes_say_what_they_say_while_it_is_collected() {
        let tk = LIGHT;
        let (_, said) = collecting(|| {
            row(
                tk,
                text::REGULAR,
                "Fonts",
                Some("Pick one.".into()),
                Vec::new(),
            );
            row(tk, text::REGULAR, "", None, Vec::new());
            row(tk, text::REGULAR, "Zoom", None, Vec::new());
        });
        // A row with no words (a field's row, say) says nothing to search.
        assert_eq!(
            said,
            vec![
                super::Said {
                    label: "Fonts".into(),
                    detail: Some("Pick one.".into())
                },
                super::Said {
                    label: "Zoom".into(),
                    detail: None
                },
            ]
        );
        // Outside, nothing is kept.
        let (_, none) = collecting(|| ());
        assert!(none.is_empty());
    }

    #[test]
    fn collecting_inside_collecting_keeps_each_to_its_own_rows() {
        let tk = LIGHT;
        let (inner, outer) = collecting(|| {
            row(tk, text::REGULAR, "Outer", None, Vec::new());
            let (_, inner) = collecting(|| {
                row(tk, text::REGULAR, "Inner", None, Vec::new());
            });
            row(tk, text::REGULAR, "Outer again", None, Vec::new());
            inner
        });
        assert_eq!(
            inner
                .iter()
                .map(|said| said.label.as_ref())
                .collect::<Vec<_>>(),
            ["Inner"]
        );
        assert_eq!(
            outer
                .iter()
                .map(|said| said.label.as_ref())
                .collect::<Vec<_>>(),
            ["Outer", "Outer again"]
        );
    }

    #[test]
    fn only_the_first_row_with_the_words_scrolls_the_page() {
        let handle = ScrollHandle::new();
        lighting(vec!["font".into()], (&handle, "k".into()), || {
            assert!(matches!(lit_for(&said("Fonts", None)), Lit::First(..)));
            assert!(matches!(lit_for(&said("Other", None)), Lit::No));
            assert!(matches!(lit_for(&said("Font size", None)), Lit::Yes));
            // A row with no words is never lit, whatever is searched for.
            assert!(matches!(lit_for(&said("", None)), Lit::No));
        });
        // Nothing is lit once the search is over, or when nothing was searched for.
        assert!(matches!(lit_for(&said("Fonts", None)), Lit::No));
        lighting(Vec::new(), (&handle, "k".into()), || {
            assert!(matches!(lit_for(&said("Fonts", None)), Lit::No));
        });
    }
}
