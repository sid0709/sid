//! A hint under the pointer, as the Mac shows one over a button. The page's native view
//! covers what the window draws, so a hint over the page cuts its own opening in it.

use gpui::{
    AnyView, App, AppContext as _, Context, IntoElement, Render, SharedString, Window, div,
    prelude::*, px,
};

use crate::viewport::{self, Opening};

/// How round a pill is asked to be: all it can be at its height, as `rounded_full` has it.
const PILL: i32 = 9999;

struct Hint {
    text: SharedString,
    opening: Opening,
    dark: bool,
}

impl Render for Hint {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let tokens = design_tokens::Tokens::of(self.dark);
        // Below the pointer, clear of it. The hint is a pill of ink with the page's own colour as
        // its text, as the canvas draws its tips.
        div().pt(px(18.)).child(
            div()
                .relative()
                .max_w(px(320.))
                .px(px(10.))
                .py(px(2.))
                .rounded_full()
                .bg(tokens.primary)
                .font_family(design_tokens::text::FAMILY)
                .text_size(px(12.))
                .line_height(px(20.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(tokens.on_primary)
                .child(viewport::capture(self.opening.clone(), PILL, &[]))
                .child(self.text.clone()),
        )
    }
}

/// What `.tooltip` asks for: a hint saying `text`, over the page whose opening is `opening`.
pub(crate) fn hint(
    text: impl Into<SharedString>,
    opening: Opening,
    dark: bool,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| {
        cx.new(|_| Hint {
            text: text.clone(),
            opening: opening.clone(),
            dark,
        })
        .into()
    }
}
