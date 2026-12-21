//! The parts of the model picker's sheet: the line of its filter (the box that keeps the models
//! that read images, how many are shown, and the button that fetches the list again) and a model
//! of its list (its name and id on the left, its prices on the right, a tick when it is chosen).

use design_tokens::{Tokens, radius, text};
use design_ui::{Checkbox, icon};
use gpui::{
    AnyElement, App, ClickEvent, ElementId, FontWeight, SharedString, Window, div, prelude::*, px,
};

use super::super::parts::plain;
use crate::{
    agent_settings::CatalogModel,
    locale::{phrase, t},
};

/// The height of the filter's line and of the button in it.
const BAR: f32 = 28.;
/// Between the name of a model and its prices.
const ROW_GAP: f32 = 12.;

type Press = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// The filter's line: the box with its words on the left, the count and the refresh on the right.
pub(super) fn filter_bar(
    tk: Tokens,
    images: bool,
    (shown, loading): (usize, bool),
    toggle: Press,
    refresh: Press,
) -> AnyElement {
    let images_only = div()
        .id("agent-model-images")
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(8.))
        .cursor_pointer()
        .child(Checkbox::new(plain(tk), "agent-model-images-box", images))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(text::DETAIL.size)
                .line_height(text::DETAIL.line_height)
                .child(t("Only models that read images")),
        )
        .on_click(toggle);
    let count = div()
        .flex_none()
        .text_size(text::CAPTION.size)
        .line_height(text::CAPTION.line_height)
        .text_color(tk.ink_tertiary)
        .child(if loading {
            t("Loading").to_owned()
        } else {
            phrase("{} shown", &[&shown])
        });
    let again = div()
        .id("agent-model-refresh")
        .flex_none()
        .h(px(BAR))
        .px(px(8.))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded(radius::button(BAR))
        .text_size(text::CAPTION.size)
        .line_height(text::CAPTION.line_height)
        .text_color(tk.ink_secondary)
        .cursor_pointer()
        .hover(move |style| style.bg(tk.hover_ghost))
        .child(icon("refresh-list", px(15.), tk.ink_secondary))
        .child(t("Refresh"))
        .on_click(refresh);
    div()
        .h(px(BAR))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(images_only)
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .child(count)
                .child(again),
        )
        .into_any_element()
}

/// A model of the list: its name over its id, its prices for input and output on the right, and
/// a tick on a quiet ground when it is the one chosen.
pub(super) fn model_row(
    tk: Tokens,
    medium: FontWeight,
    id: impl Into<ElementId>,
    model: &CatalogModel,
    chosen: bool,
    pick: Press,
) -> AnyElement {
    let words = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(1.))
        .child(
            div()
                .truncate()
                .text_size(text::BODY.size)
                .line_height(text::BODY.line_height)
                .font_weight(medium)
                .child(model.name.clone()),
        )
        .child(
            div()
                .truncate()
                .text_size(text::CAPTION.size)
                .line_height(text::CAPTION.line_height)
                .text_color(tk.ink_tertiary)
                .child(model.id.clone()),
        );
    // "$0.10 / 1M in · $0.50 / 1M out": one price a line, so neither is cut.
    let prices = model
        .short_price
        .split(" · ")
        .map(|price| SharedString::from(price.to_owned()))
        .collect::<Vec<_>>();
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(ROW_GAP))
        .px(px(10.))
        .py(px(7.))
        .rounded(radius::ROW)
        .cursor_pointer()
        .when(chosen, |row| row.bg(tk.fill_chip))
        .when(!chosen, |row| {
            row.hover(move |style| style.bg(tk.hover_ghost))
        })
        .child(words)
        .when(!model.short_price.is_empty(), |row| {
            row.child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_end()
                    .text_size(text::CAPTION.size)
                    .line_height(text::CAPTION.line_height)
                    .text_color(tk.ink_secondary)
                    .children(prices),
            )
        })
        .child(
            div()
                .flex_none()
                .size(px(16.))
                .flex()
                .items_center()
                .justify_center()
                .when(chosen, |slot| slot.child(icon("tick", px(14.), tk.ink))),
        )
        .on_click(pick)
        .into_any_element()
}

/// What the list says when no model is left after the search and the filter.
pub(super) fn nothing_found(tk: Tokens) -> AnyElement {
    div()
        .py(px(16.))
        .flex()
        .justify_center()
        .text_size(text::DETAIL.size)
        .line_height(text::DETAIL.line_height)
        .text_color(tk.ink_tertiary)
        .child(t("No model matches."))
        .into_any_element()
}
