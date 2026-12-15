//! The preview of the live mission's tab on its card (docs/full-agent-harness.md §11 W4): the page as the run saw it at
//! its last look, and a link to the tab itself in the browser, where the run goes on. The person can take the tab over
//! from here, and give it back (§11 W4b): while they have it, the run waits.

use gpui::{Context, Div, FontWeight, ObjectFit, SharedString, div, img, prelude::*, px};

use crate::{
    AgentHome, LiveRequest,
    model::{Mission, MissionStatus},
    theme::SfTheme,
};

/// The preview, for a card `width` wide, while the mission works or waits for the person; none before its first look
/// unless the person has its tab.
pub(super) fn render_preview(
    m: &Mission,
    width: f32,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Option<Div> {
    if !matches!(m.status, MissionStatus::Running | MissionStatus::NeedsYou) {
        return None;
    }
    if m.preview.is_none() && !m.taken {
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
            .children(m.preview.clone().map(|picture| {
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
                    )
            }))
            .when(m.taken, |preview| {
                preview.child(
                    div()
                        .text_size(px(11.5))
                        .text_color(theme.ink2)
                        .child("You have the tab. Sid waits until you give it back."),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(hand_button(m, theme, cx))
                    .child(link(
                        format!("open-tab-{}", m.id),
                        "Open tab ↗",
                        theme,
                        cx,
                        LiveRequest::OpenTab,
                    )),
            ),
    )
}

/// Take over while the run works, Give back while the person has the tab.
fn hand_button(m: &Mission, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let (words, request) = if m.taken {
        ("Give back to Sid", LiveRequest::GiveBack)
    } else if m.status == MissionStatus::Running {
        ("Take over", LiveRequest::TakeOver)
    } else {
        return div();
    };
    link(format!("hand-{}", m.id), words, theme, cx, request)
}

fn link(
    id: String,
    words: &'static str,
    theme: SfTheme,
    cx: &Context<AgentHome>,
    request: LiveRequest,
) -> Div {
    div().child(
        div()
            .id(SharedString::from(id))
            .text_size(px(11.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.acc)
            .cursor_pointer()
            .child(words)
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(request.clone()))),
    )
}
