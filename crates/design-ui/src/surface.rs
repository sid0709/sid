//! A card of rows, and a row: the canvas's `border-radius: 16px; box-shadow: 0 0 0 1px …` card
//! whose rows are `padding: 14px 18px; gap: 14px` with an inset hairline under each.

use design_tokens::{Tokens, radius, row, shadow, text};
use gpui::{AnyElement, App, Div, SharedString, Window, div, prelude::*, px};

use crate::Ui;

/// A card of rows on a panel: white, rounded, inside a hairline ring and a soft shadow that take
/// no room, with a hairline under each row.
#[derive(IntoElement)]
pub struct Card {
    ui: Ui,
    rows: Vec<AnyElement>,
}

impl Card {
    pub fn new(ui: Ui) -> Self {
        Self {
            ui,
            rows: Vec::new(),
        }
    }

    pub fn row(mut self, row: impl IntoElement) -> Self {
        self.rows.push(row.into_any_element());
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = AnyElement>) -> Self {
        self.rows.extend(rows);
        self
    }
}

impl RenderOnce for Card {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        let last = self.rows.len().saturating_sub(1);
        div()
            .relative()
            .flex()
            .flex_col()
            .rounded(radius::CARD)
            .bg(tk.card)
            .shadow(shadow(tk.card_edge))
            .children(self.rows.into_iter().enumerate().map(|(index, row)| {
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .child(row)
                    .when(index < last, |slot| slot.child(divider(tk)))
            }))
            // The last row's hairline follows the card's rounded bottom, as the canvas's inset
            // shadow does inside its rounded corners.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(radius::CARD)
                    .border_b_1()
                    .border_color(tk.hairline_faint),
            )
    }
}

/// The hairline under a row, drawn over its bottom edge so that it takes no room.
fn divider(tk: Tokens) -> Div {
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom_0()
        .h(px(1.))
        .bg(tk.hairline_faint)
}

/// A row: its label and the detail under it on the left, its controls at the right, in the
/// middle of its height. The words wrap; the controls keep their width.
#[derive(IntoElement)]
pub struct Row {
    ui: Ui,
    lead: Option<AnyElement>,
    label: SharedString,
    detail: Option<SharedString>,
    controls: Vec<AnyElement>,
}

impl Row {
    pub fn new(ui: Ui, label: impl Into<SharedString>) -> Self {
        Self {
            ui,
            lead: None,
            label: label.into(),
            detail: None,
            controls: Vec::new(),
        }
    }

    /// What stands before the words: an icon, a colour.
    pub fn lead(mut self, lead: impl IntoElement) -> Self {
        self.lead = Some(lead.into_any_element());
        self
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// The detail, when there is one.
    pub fn detail_if(mut self, detail: Option<SharedString>) -> Self {
        self.detail = detail;
        self
    }

    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.controls.push(control.into_any_element());
        self
    }

    pub fn controls(mut self, controls: impl IntoIterator<Item = AnyElement>) -> Self {
        self.controls.extend(controls);
        self
    }
}

impl RenderOnce for Row {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Ui { tk, medium } = self.ui;
        div()
            .flex()
            .items_center()
            .gap(row::GAP)
            .px(row::PAD_X)
            .py(row::PAD_Y)
            .when_some(self.lead, |row_, lead| {
                row_.child(div().flex_none().child(lead))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(row::TEXT_GAP)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .text_size(text::LABEL.size)
                            .line_height(text::LABEL.line_height)
                            .font_weight(medium)
                            .child(self.label),
                    )
                    .when_some(self.detail, |words, detail| {
                        words.child(
                            div()
                                .flex()
                                .flex_col()
                                .text_size(text::DETAIL.size)
                                .line_height(text::DETAIL.line_height)
                                .text_color(tk.ink_secondary)
                                .child(detail),
                        )
                    }),
            )
            .when(!self.controls.is_empty(), |row_| {
                row_.child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(row::CONTROL_GAP)
                        .children(self.controls),
                )
            })
    }
}

/// What a row says at its end where it has nothing to press: a setting fixed as it is, a count.
#[derive(IntoElement)]
pub struct Value {
    ui: Ui,
    said: SharedString,
    good: bool,
}

impl Value {
    pub fn new(ui: Ui, said: impl Into<SharedString>) -> Self {
        Self {
            ui,
            said: said.into(),
            good: false,
        }
    }

    /// Said of something as it should be, such as an app that is connected: in the colour of
    /// success.
    pub fn good(mut self) -> Self {
        self.good = true;
        self
    }
}

impl RenderOnce for Value {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .text_size(text::DETAIL.size)
            .line_height(text::DETAIL.line_height)
            .text_color(if self.good {
                self.ui.tk.success
            } else {
                self.ui.tk.ink_secondary
            })
            .whitespace_nowrap()
            .child(self.said)
    }
}
