//! What the composer says when pointed at: the hints of the model, and the tip that shows them.

use super::*;

/// A warning when the driving model cannot read images and the agent will send it screenshots.
pub(super) fn model_warning(
    model: Option<&CatalogModel>,
    view: AgentViewMode,
) -> Option<&'static str> {
    (model.is_some_and(|model| !model.sees_images()) && view != AgentViewMode::Dom)
        .then(|| t(BLIND))
}

/// What the model button says when pointed at, with the driving model's price: on a plan, that it has none per token.
pub(super) fn model_help(model: Option<&CatalogModel>, plan: Option<Subscription>) -> String {
    let price = match (plan, model) {
        (Some(plan), _) => format!(" {}", plan.price_note()),
        (None, Some(model)) => phrase(" It costs {} per 1M tokens.", &[&model.short_price]),
        (None, None) => String::new(),
    };
    format!(
        "{}{price}",
        t(
            "The model that drives the page. The checks between its batches use the runner's decision model."
        )
    )
}

/// A few words shown while the pointer rests on a control.
struct Tip {
    text: SharedString,
    palette: Palette,
}

impl Render for Tip {
    fn render(&mut self, _: &mut Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        // A pill of ink with the panel's own colour as its text, as the canvas draws its tips.
        let tokens = design_tokens::Tokens::of(self.palette.dark);
        div()
            .max_w(px(300.))
            .px(px(10.))
            .py(px(3.))
            .rounded(px(12.))
            .bg(tokens.primary)
            .font_family(design_tokens::text::FAMILY)
            .text_size(px(12.))
            .line_height(px(18.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(tokens.on_primary)
            .child(self.text.clone())
    }
}

pub(crate) fn tip(
    text: impl Into<SharedString>,
    palette: Palette,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| {
        let text = text.clone();
        cx.new(|_| Tip { text, palette }).into()
    }
}
