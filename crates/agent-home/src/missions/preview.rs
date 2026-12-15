//! The preview of the live mission's tab on its card (docs/full-agent-harness.md §11 W4): the page as the run saw it at
//! its last look, and a link to the tab itself in the browser, where the run goes on.

use gpui::{Context, Div, FontWeight, ObjectFit, SharedString, div, img, prelude::*, px};

use crate::{
    AgentHome, LiveRequest,
    model::{Mission, MissionStatus},
    theme::SfTheme,
};

/// The preview, for a card `width` wide, while the mission works or waits for the person; none before its first look.
pub(super) fn render_preview(
    m: &Mission,
    width: f32,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Option<Div> {
    let picture = m.preview.clone()?;
    if !matches!(m.status, MissionStatus::Running | MissionStatus::NeedsYou) {
        return None;
    }
    let inner = (width - 32.0).max(120.0);
    Some(
        div()
            .px(px(16.0))
            .pb(px(12.0))
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(
                div()
                    .w(px(inner))
                    .h(px(inner * 0.625))
                    .rounded(px(10.0))
                    .overflow_hidden()
                    .border_1()
                    .border_color(theme.brd)
                    .child(
                        img(picture)
                            .w(px(inner))
                            .h(px(inner * 0.625))
                            .object_fit(ObjectFit::Cover),
                    ),
            )
            .child(
                div().flex().justify_end().child(
                    div()
                        .id(SharedString::from(format!("open-tab-{}", m.id)))
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.acc)
                        .cursor_pointer()
                        .child("Open tab ↗")
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(LiveRequest::OpenTab))),
                ),
            ),
    )
}
