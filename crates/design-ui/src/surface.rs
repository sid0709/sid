//! A card of rows, and a row: the canvas's `border-radius: 16px; box-shadow: 0 0 0 1px …` card
//! whose rows are `padding: 14px 18px; gap: 14px` with an inset hairline under each.

use design_tokens::{Tokens, quote, radius, row, shadow, text};
use gpui::{AnyElement, App, Div, ElementId, SharedString, Window, div, prelude::*, px};

use crate::{Press, Ui};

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
    link: Option<(ElementId, Press)>,
    detail: Option<SharedString>,
    under: Vec<AnyElement>,
    top: bool,
    lit: bool,
    controls: Vec<AnyElement>,
}

impl Row {
    pub fn new(ui: Ui, label: impl Into<SharedString>) -> Self {
        Self {
            ui,
            lead: None,
            label: label.into(),
            link: None,
            detail: None,
            under: Vec::new(),
            top: false,
            lit: false,
            controls: Vec::new(),
        }
    }

    /// A row a search led to: on the wash of the colour of links.
    pub fn lit(mut self, lit: bool) -> Self {
        self.lit = lit;
        self
    }

    /// The words lead somewhere when pressed, such as to the page the row names: they take the
    /// colour of a link while the pointer is over them.
    pub fn link(mut self, id: impl Into<ElementId>, press: Press) -> Self {
        self.link = Some((id.into(), press));
        self
    }

    /// What the row shows under its words: a quote, a note, where something came from.
    pub fn under(mut self, part: impl IntoElement) -> Self {
        self.under.push(part.into_any_element());
        self
    }

    /// The row's parts stand at its top, as those of a row of several lines do; what stands
    /// before the words keeps to their first line.
    pub fn top(mut self) -> Self {
        self.top = true;
        self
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
        let label = div()
            .flex()
            .flex_col()
            .text_size(text::LABEL.size)
            .line_height(text::LABEL.line_height)
            .font_weight(medium)
            .child(self.label);
        let label = match self.link {
            Some((id, press)) => label
                .id(id)
                .cursor_pointer()
                .hover(move |words| words.text_color(tk.link))
                .on_click(move |event, window, cx| press(event, window, cx))
                .into_any_element(),
            None => label.into_any_element(),
        };
        let top = self.top;
        div()
            .relative()
            .flex()
            .when(top, |row_| row_.items_start())
            .when(!top, |row_| row_.items_center())
            .gap(row::GAP)
            .px(row::PAD_X)
            .py(row::PAD_Y)
            // The wash of a row a search led to lies under its words, inside the row, with
            // corners of its own, so that a card's rounded corners are not squared by it.
            .when(self.lit, |row_| {
                row_.child(
                    div()
                        .absolute()
                        .top(row::LIT_INSET_Y)
                        .bottom(row::LIT_INSET_Y)
                        .left(row::LIT_INSET_X)
                        .right(row::LIT_INSET_X)
                        .rounded(radius::ROW)
                        .bg(tk.link_wash),
                )
            })
            .when_some(self.lead, |row_, lead| {
                row_.child(
                    div()
                        .flex_none()
                        .when(top, |lead_| {
                            lead_.flex().items_center().min_h(text::LABEL.line_height)
                        })
                        .child(lead),
                )
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(row::TEXT_GAP)
                    .child(label)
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
                    })
                    .children(self.under),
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

/// Small words under a row's own: a note, where something came from.
#[derive(IntoElement)]
pub struct Detail {
    ui: Ui,
    said: SharedString,
}

impl Detail {
    pub fn new(ui: Ui, said: impl Into<SharedString>) -> Self {
        Self {
            ui,
            said: said.into(),
        }
    }
}

impl RenderOnce for Detail {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .text_size(text::DETAIL.size)
            .line_height(text::DETAIL.line_height)
            .text_color(self.ui.tk.ink_secondary)
            .child(self.said)
    }
}

/// Small words that lead somewhere when pressed, such as a picture's address: in the colour of a
/// link while the pointer is over them.
#[derive(IntoElement)]
pub struct LinkLine {
    ui: Ui,
    id: ElementId,
    said: SharedString,
    press: Press,
}

impl LinkLine {
    pub fn new(
        ui: Ui,
        id: impl Into<ElementId>,
        said: impl Into<SharedString>,
        press: Press,
    ) -> Self {
        Self {
            ui,
            id: id.into(),
            said: said.into(),
            press,
        }
    }
}

impl RenderOnce for LinkLine {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        let press = self.press;
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .text_size(text::DETAIL.size)
            .line_height(text::DETAIL.line_height)
            .text_color(tk.ink_secondary)
            .cursor_pointer()
            .hover(move |words| words.text_color(tk.link))
            .on_click(move |event, window, cx| press(event, window, cx))
            .child(self.said)
    }
}

/// A passage quoted from a page, set off by a bar in the colour of links.
#[derive(IntoElement)]
pub struct Quote {
    ui: Ui,
    said: SharedString,
}

impl Quote {
    pub fn new(ui: Ui, said: impl Into<SharedString>) -> Self {
        Self {
            ui,
            said: said.into(),
        }
    }
}

impl RenderOnce for Quote {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let tk = self.ui.tk;
        div()
            .flex()
            .flex_col()
            .pl(quote::PAD)
            .border_l(quote::BAR)
            .border_color(tk.link)
            .text_size(text::DETAIL.size)
            .line_height(text::DETAIL.line_height)
            .text_color(tk.ink)
            .child(self.said)
    }
}
