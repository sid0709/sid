//! The parts Settings is drawn with in GPUI, on Sid's design tokens: a section's head, a group of
//! rows under a heading, a card of rows, a row, a row that leads elsewhere, a switch, a pill
//! button, the search field and the items of the list of sections (the choices are in
//! `choices.rs`). Each takes what it shows and what a press does, and nothing of the window, so
//! the tests draw them as the window does.

use design_tokens::{Tokens, radius, shadow, switch as track, text};
use gpui::{
    AnyElement, App, ClickEvent, Div, ElementId, FontWeight, SharedString, Stateful, Window, div,
    prelude::*, px, svg, transparent_black,
};

/// What a press does, for parts that are given it among other things.
pub(super) type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// An icon of Settings' sections, as the page draws it (`icons::Icons` serves `settings/…`).
pub(super) fn icon(name: &str, size: f32, color: gpui::Rgba) -> gpui::Svg {
    svg()
        .path(SharedString::from(format!("settings/{name}")))
        .size(px(size))
        .flex_none()
        .text_color(color)
}

/// A section's title and the line that says what it is for, over its cards.
pub(super) fn section_head(tk: Tokens, title: &'static str, line: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(text::TITLE.size)
                .line_height(text::TITLE.line_height)
                .font_weight(text::SEMIBOLD)
                .child(title),
        )
        .when(!line.is_empty(), |head| {
            head.child(
                div()
                    .text_size(text::BODY.size)
                    .line_height(text::BODY.line_height)
                    .text_color(tk.ink_secondary)
                    .child(line),
            )
        })
}

/// A group of rows under a heading of its own and the line that says what they are for.
pub(super) fn group(tk: Tokens, title: &'static str, line: &'static str, card: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .mt(px(16.))
        .child(
            div()
                .px(px(2.))
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(text::LEAD.size)
                        .line_height(text::LEAD.line_height)
                        .font_weight(text::SEMIBOLD)
                        .child(title),
                )
                .when(!line.is_empty(), |head| {
                    head.child(
                        div()
                            .text_size(text::DETAIL.size)
                            .line_height(text::DETAIL.line_height)
                            .text_color(tk.ink_secondary)
                            .child(line),
                    )
                }),
        )
        .child(card)
}

/// A card of rows, with a hairline between each two.
pub(super) fn card(tk: Tokens, rows: Vec<AnyElement>) -> Div {
    let mut card = div()
        .flex()
        .flex_col()
        .rounded(radius::CARD)
        .bg(tk.card)
        .border_1()
        .border_color(tk.hairline)
        .shadow(shadow(tk.shadow_soft));
    for (index, row) in rows.into_iter().enumerate() {
        card = card.child(
            div()
                .when(index > 0, |row| {
                    row.border_t_1().border_color(tk.hairline_faint)
                })
                .child(row),
        );
    }
    card
}

/// A row: its label and detail on the left, its controls on the right.
pub(super) fn row(
    tk: Tokens,
    medium: FontWeight,
    label: impl Into<SharedString>,
    detail: Option<SharedString>,
    controls: Vec<AnyElement>,
) -> AnyElement {
    div()
        .flex()
        .items_center()
        .gap(px(14.))
        .px(px(18.))
        .py(px(14.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(text::LABEL.size)
                        .line_height(text::LABEL.line_height)
                        .font_weight(medium)
                        .child(label.into()),
                )
                .when_some(detail, |texts, detail| {
                    texts.child(
                        div()
                            .text_size(text::DETAIL.size)
                            .line_height(text::DETAIL.line_height)
                            .text_color(tk.ink_secondary)
                            .child(detail),
                    )
                }),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(8.))
                .children(controls),
        )
        .into_any_element()
}

/// A switch: a pill track, ink when it is on, with its knob at the end it is turned to.
pub(super) fn switch(
    tk: Tokens,
    id: impl Into<ElementId>,
    on: bool,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let knob = if on {
        track::INSET + track::TRAVEL
    } else {
        track::INSET
    };
    div()
        .id(id)
        .flex_none()
        .relative()
        .w(track::WIDTH)
        .h(track::HEIGHT)
        .rounded(radius::PILL)
        .bg(if on { tk.switch_on } else { tk.switch_off })
        .cursor_pointer()
        .on_click(press)
        .child(
            div()
                .absolute()
                .top(track::INSET)
                .left(knob)
                .size(track::KNOB)
                .rounded(radius::PILL)
                .bg(tk.switch_knob)
                .shadow(shadow(tk.shadow_knob)),
        )
}

/// A pill button with a hairline round it.
pub(super) fn button(
    tk: Tokens,
    medium: FontWeight,
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(34.))
        .px(px(14.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::PILL)
        .border_1()
        .border_color(tk.hairline_strong)
        .text_size(text::DETAIL.size)
        .line_height(text::DETAIL.line_height)
        .font_weight(medium)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |style| style.bg(tk.fill_hover))
        .on_click(press)
        .child(label.into())
}

/// What leads elsewhere, at the end of a row: a pill with what it leads to (when something is said
/// of it) and a chevron, which lights up under the pointer, as the canvas draws a link.
pub(super) fn link_pill(
    tk: Tokens,
    id: impl Into<ElementId>,
    value: Option<SharedString>,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(32.))
        .min_w(px(32.))
        .when_some(value.as_ref(), |pill, _| pill.pl(px(12.)).pr(px(8.)))
        .when(value.is_none(), |pill| pill.px(px(8.)))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .rounded(radius::PILL)
        .text_size(text::DETAIL.size)
        .line_height(text::DETAIL.line_height)
        .text_color(tk.ink_secondary)
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |style| style.bg(tk.fill_hover))
        .on_click(press)
        .when_some(value, |pill, value| pill.child(value))
        .child(icon("chevron-right", 13., tk.ink_secondary))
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
pub(super) fn search_field(tk: Tokens, input: impl IntoElement, focused: bool) -> Div {
    div()
        .h(px(40.))
        .px(px(12.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(radius::FIELD)
        .bg(tk.card)
        .border_1()
        .border_color(if focused { tk.ink } else { tk.hairline_control })
        .cursor_text()
        .child(icon("search", 15., tk.ink_tertiary))
        .child(div().flex_1().min_w_0().child(input))
}

/// The name of a group in the list of sections.
pub(super) fn group_label(tk: Tokens, label: &'static str) -> Div {
    div()
        .px(px(10.))
        .pt(px(16.))
        .pb(px(6.))
        .text_size(text::CAPTION.size)
        .line_height(text::CAPTION.line_height)
        .font_weight(text::SEMIBOLD)
        .text_color(tk.ink_tertiary)
        .child(label)
}

/// An item of the list of sections: its icon and its name. The section shown is a card with a
/// soft shadow, and its icon is ink.
pub(super) fn nav_item(
    tk: Tokens,
    medium: FontWeight,
    id: impl Into<ElementId>,
    (glyph, label): (&'static str, &'static str),
    chosen: bool,
    press: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(38.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(radius::ROW)
        .border_1()
        .cursor_pointer()
        .when(chosen, |item| {
            item.bg(tk.card)
                .border_color(tk.hairline)
                .shadow(shadow(tk.shadow_chosen))
                .font_weight(text::SEMIBOLD)
        })
        .when(!chosen, |item| {
            item.border_color(transparent_black())
                .font_weight(medium)
                .hover(move |style| style.bg(tk.fill_hover))
        })
        .on_click(press)
        .child(icon(glyph, 16., if chosen { tk.ink } else { tk.ink_icon }))
        .child(div().flex_1().min_w_0().truncate().child(label))
}
