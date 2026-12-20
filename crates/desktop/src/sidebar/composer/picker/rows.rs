//! The rows of the list of models: the model that matches, and the id typed that the list does not have.

use design_tokens::Tokens;

use super::*;

/// The list while an id is typed that it does not have: the offer to use it, which is shorter
/// than a model's row, over the models that match.
pub(super) fn typed_list(
    typed: &str,
    models: &[CatalogModel],
    shown: &[usize],
    chosen: &str,
    height: f32,
    browser: WeakEntity<BrowserWindow>,
    palette: Palette,
) -> AnyElement {
    let offer = typed_row(typed).on_click(pick(typed.to_owned(), browser.clone()));
    let rows = shown.iter().enumerate().map(|(index, &at)| {
        let model = &models[at];
        let separator = if index == 0 { AFTER_TYPED } else { 8. };
        model_row(model, model.id == chosen, Some(separator), palette)
            .on_click(pick(model.id.clone(), browser.clone()))
    });
    div()
        // Another id starts the list at its top.
        .id(SharedString::from(format!("sid-models-typed-{typed}")))
        .h(px(height))
        .flex_none()
        .flex()
        .flex_col()
        .overflow_y_scroll()
        .child(offer)
        .children(rows)
        .into_any_element()
}

fn typed_row(id: &str) -> Stateful<Div> {
    div()
        .id("sid-model-typed")
        .h(px(TYPED_ROW))
        .w_full()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .pt(px(4.5))
        .pb(px(3.5))
        .pl(px(8.))
        .pr(px(10.))
        .text_size(px(13.))
        .line_height(px(16.))
        .child(
            symbol("keyboard", 24., 16., SYSTEM_BLUE)
                .h(px(10.))
                .items_center(),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(phrase("Use “{}” as the model id", &[&id])),
        )
}

/// One model of the list, with the line that parts it from the row above, from `separator` on.
pub(super) fn model_row(
    model: &CatalogModel,
    chosen: bool,
    separator: Option<f32>,
    palette: Palette,
) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    let line = tokens.hairline_card;
    div()
        .id(SharedString::from(model.id.clone()))
        .relative()
        .h(px(ROW))
        .w_full()
        .flex_none()
        .flex()
        .items_start()
        .gap(px(16.))
        .pt(px(6.))
        .pl(px(8.))
        .pr(px(10.))
        .when(chosen, |row| row.bg(tokens.fill_chip))
        .when_some(separator, |row, from| {
            row.child(
                div()
                    .absolute()
                    .top(px(-1.))
                    .left(px(from))
                    .right_0()
                    .h(px(1.))
                    .bg(line),
            )
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .truncate()
                        .text_size(px(13.))
                        .line_height(px(16.))
                        .child(model.name.clone()),
                )
                .child(caption(model.id.clone(), palette).truncate()),
        )
        .child(
            div()
                .flex_none()
                .max_w(px(270.))
                .pt(px(4.))
                .flex()
                .flex_col()
                .items_end()
                .gap(px(2.))
                .child(modalities(&model.inputs, palette))
                .child(
                    caption(model.short_price.clone(), palette)
                        .max_w_full()
                        .truncate()
                        .font_weight(MEDIUM),
                ),
        )
}
