//! Settings' names for the parts it is drawn with: a group of rows under a heading, a card of rows,
//! a row, a switch, a pill button, the link at a row's end, the search over the list of sections
//! and its items. Each builds a part of `design_ui`, which draws it from the design tokens and moves
//! it as the canvas does; nothing here sets a size, a colour or a motion of its own. The choices are
//! in `choices.rs`, the fields and sheets in `forms.rs`.

use design_tokens::{Tokens, text};
use design_ui::{Button, Card, Group, LinkPill, NavItem, NavLabel, Row, SearchField, Switch, Ui};
use gpui::{AnyElement, App, ClickEvent, ElementId, FontWeight, SharedString, Window, prelude::*};

pub(super) use design_ui::Press;

use super::seen::{Said, seen};

/// The parts of `tk` whose words are not drawn in the medium weight.
pub(super) fn plain(tk: Tokens) -> Ui {
    Ui::new(tk, text::FAMILY)
}

/// A group of rows under a heading of its own and the line that says what they are for.
pub(super) fn group(
    tk: Tokens,
    title: impl Into<SharedString>,
    line: impl Into<SharedString>,
    card: impl IntoElement,
) -> Group {
    Group::new(plain(tk), title, card).line(line)
}

/// A card of rows, with a hairline under each.
pub(super) fn card(tk: Tokens, rows: Vec<AnyElement>) -> Card {
    Card::new(plain(tk)).rows(rows)
}

/// A row: its label and detail on the left, its controls on the right.
pub(super) fn row(
    tk: Tokens,
    medium: FontWeight,
    label: impl Into<SharedString>,
    detail: Option<SharedString>,
    controls: Vec<AnyElement>,
) -> AnyElement {
    let label = label.into();
    seen(
        Said {
            label: label.clone(),
            detail: detail.clone(),
        },
        move |lit| {
            Row::new(Ui { tk, medium }, label)
                .detail_if(detail)
                .lit(lit)
                .controls(controls)
                .into_any_element()
        },
    )
}

/// A row with something before its words: an icon, a colour.
pub(super) fn led_row(
    tk: Tokens,
    medium: FontWeight,
    lead: impl IntoElement,
    label: impl Into<SharedString>,
    detail: Option<SharedString>,
    controls: Vec<AnyElement>,
) -> AnyElement {
    let label = label.into();
    seen(
        Said {
            label: label.clone(),
            detail: detail.clone(),
        },
        move |lit| {
            Row::new(Ui { tk, medium }, label)
                .lead(lead)
                .detail_if(detail)
                .lit(lit)
                .controls(controls)
                .into_any_element()
        },
    )
}

/// A switch, whose knob slides when it turns.
pub(super) fn switch(
    tk: Tokens,
    id: impl Into<ElementId>,
    on: bool,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Switch {
    Switch::new(plain(tk), id, on).on_click(press)
}

/// A pill button with a hairline round it.
pub(super) fn button(
    tk: Tokens,
    medium: FontWeight,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Button {
    Button::new(Ui { tk, medium }, id, label).on_click(press)
}

/// What leads elsewhere, at the end of a row: a pill with what it leads to, when something is
/// said of it, and a chevron.
pub(super) fn link_pill(
    tk: Tokens,
    id: impl Into<ElementId>,
    value: Option<SharedString>,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> LinkPill {
    LinkPill::new(plain(tk), id).value(value).on_click(press)
}

/// A row that leads to another page: its words, and the link at its end.
pub(super) fn link_row(
    tk: Tokens,
    medium: FontWeight,
    id: impl Into<ElementId>,
    (label, detail): (SharedString, Option<SharedString>),
    value: Option<SharedString>,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let pill = link_pill(tk, id, value, press);
    row(tk, medium, label, detail, vec![pill.into_any_element()])
}

/// The search over the list of sections: a field with a magnifier before what is typed.
pub(super) fn search_field(tk: Tokens, input: impl IntoElement, focused: bool) -> SearchField {
    SearchField::new(plain(tk), input, focused)
}

/// The name of a group in the list of sections; the first sits closer to the search.
pub(super) fn group_label(tk: Tokens, label: &'static str, first: bool) -> NavLabel {
    NavLabel::new(plain(tk), label).first(first)
}

/// An item of the list of sections: its icon and its name, a card when it is the section shown.
pub(super) fn nav_item(
    tk: Tokens,
    medium: FontWeight,
    id: impl Into<ElementId>,
    (glyph, label): (&'static str, &'static str),
    chosen: bool,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> NavItem {
    NavItem::new(Ui { tk, medium }, id, format!("settings/{glyph}"), label)
        .chosen(chosen)
        .on_click(press)
}
