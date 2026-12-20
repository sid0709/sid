//! Settings' names for the parts for typing and asking: a field of a form, the primary button that
//! does what a sheet is for, a button with only an icon, a sheet over the section, and the notice
//! of how a change went. Each is `design_ui`'s.

use design_tokens::Tokens;
use design_ui::{Button, Field, IconButton, Notice, Sheet, Ui};
use gpui::{AnyElement, App, ClickEvent, ElementId, FontWeight, Pixels, SharedString, Window};

use super::parts::plain;

/// A field of a form. Until it is pressed it shows what it holds, or what it is for while it is
/// empty; pressed, `typing` is the field typed in, with whether it has the keyboard.
pub(super) fn field(
    tk: Tokens,
    id: impl Into<ElementId>,
    (held, placeholder): (SharedString, &'static str),
    width: Pixels,
    typing: Option<(AnyElement, bool)>,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Field {
    Field::new(plain(tk), id, width)
        .holding(held, placeholder)
        .typing(typing)
        .on_click(press)
}

/// The button that does what a sheet is for: ink, with the card's colour on it.
pub(super) fn primary_button(
    tk: Tokens,
    medium: FontWeight,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(Ui { tk, medium }, id, label)
        .primary()
        .on_click(press)
}

/// A round button with only an icon, such as the pencil that edits a row and the bin that
/// removes it.
pub(super) fn icon_button(
    tk: Tokens,
    id: impl Into<ElementId>,
    glyph: &'static str,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> IconButton {
    IconButton::new(plain(tk), id, format!("settings/{glyph}")).on_click(press)
}

/// A sheet over the section: its title, what it says, what is in it, and its buttons at the end.
pub(super) fn sheet(
    tk: Tokens,
    (title, line): (SharedString, Option<SharedString>),
    body: Vec<AnyElement>,
    actions: Vec<AnyElement>,
) -> Sheet {
    Sheet::new(plain(tk), "native-settings-sheet", title)
        .line(line)
        .body(body)
        .actions(actions)
}

/// What the last change said, over the section.
pub(super) fn feedback(tk: Tokens, said: SharedString, error: bool) -> Notice {
    Notice::new(plain(tk), said, error)
}
