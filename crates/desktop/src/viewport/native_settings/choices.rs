//! Settings' names for the parts of a choice: chips for a few side by side, and a menu for more.
//! Both are `design_ui`'s; the menu draws its list over the window and the veil that closes it.

use design_tokens::Tokens;
use design_ui::{Chips, Menu, Ui};
use gpui::{FontWeight, SharedString};

pub(super) use design_ui::{Choice, PressDown};

use super::parts::Press;

/// A choice of a few: chips side by side, the chosen one ink, wrapping when they do not fit.
pub(super) fn chips(
    tk: Tokens,
    medium: FontWeight,
    id: SharedString,
    choices: Vec<Choice>,
    disabled: bool,
) -> Chips {
    Chips::new(Ui { tk, medium }, id, choices).disabled(disabled)
}

/// A menu of choices: a field that shows the one chosen and, when `close` is given, the list of
/// all of them under it, over a veil a press on which closes it.
pub(super) fn menu(
    tk: Tokens,
    medium: FontWeight,
    id: SharedString,
    choices: Vec<Choice>,
    close: Option<PressDown>,
    toggle: Press,
) -> Menu {
    Menu::new(Ui { tk, medium }, id, choices)
        .open(close)
        .on_toggle(toggle)
}
