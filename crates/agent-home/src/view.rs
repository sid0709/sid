//! Full Agent's screen (docs/full-agent-harness.md), as the canvas draws the browser in Full Agent mode: the
//! rail of the day at the left, the agent's panel at the right, and between them, from the top, the mission shown and
//! what may be done with it, the wires of what it uses, the page, and the row of missions. A window too narrow for
//! the rail has none; the button back to the tabs is then at the left of the header.

mod asks;
mod chat;
mod composer;
mod crew;
mod dock;
mod files;
mod header;
mod page;
mod panel;
mod participation;
mod parts;
pub(crate) mod pointer;
mod rail;
mod remembered;
mod run;
mod wires;

pub(crate) use parts::hint;
pub use participation::Participation;
pub use pointer::Pointer;

use design_tokens::{full, text};
use gpui::{Context, Div, FontWeight, IntoElement, Window, div, prelude::*, px};

use crate::{AgentHome, prompt::PromptSubmit, theme::SfTheme};

/// The screen.
pub(crate) fn render(
    home: &mut AgentHome,
    window: &mut Window,
    cx: &mut Context<AgentHome>,
) -> impl IntoElement {
    #[cfg(test)]
    crate::named::begin();
    let width = window.viewport_size().width.to_f64() as f32;
    home.settle(cx);
    home.breathe(cx);
    let theme = home.theme();
    let with_rail = width >= full::RAIL_FROM;
    div()
        .relative()
        .size_full()
        .overflow_hidden()
        .flex()
        .bg(theme.bg)
        .text_color(theme.ink)
        .font_family(text::FAMILY)
        .text_size(px(14.))
        .line_height(px(20.))
        .on_action(cx.listener(|home, _: &PromptSubmit, window, cx| home.submit(window, cx)))
        .when(with_rail, |screen| {
            screen.child(rail::render(home, theme, window, cx))
        })
        .child(middle(home, width, with_rail, theme, window, cx))
        .child(right(home, width, theme, window, cx))
        .children(note(home, theme))
}

/// The middle: the header, the wires, the page and the missions.
fn middle(
    home: &AgentHome,
    width: f32,
    with_rail: bool,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .pt(full::MARGIN)
        .pb(full::MARGIN)
        .when(!with_rail, |column| column.pl(full::MARGIN))
        .pr(full::MARGIN)
        .child(header::render(home, !with_rail, theme, window, cx))
        .child(wires::render(home, width, theme).mt(px(2.)))
        .child(page::render(home, theme, cx))
        .child(div().flex_none().h(full::MARGIN))
        .child(dock::render(home, theme, window, cx))
}

/// The right: the person above the agent's panel.
fn right(
    home: &AgentHome,
    width: f32,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Div {
    div()
        .flex_none()
        .w(full::PANEL_WIDTH + full::MARGIN)
        .h_full()
        .pt(full::MARGIN)
        .pb(full::MARGIN)
        .pr(full::MARGIN)
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(header::person(home, width, theme, window, cx))
        .child(panel::render(home, theme, window, cx))
}

/// A note for the person, for a moment, over the bottom of the screen.
fn note(home: &AgentHome, theme: SfTheme) -> Option<Div> {
    let (text, _) = home.note.as_ref()?;
    let t = theme.t;
    Some(
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(26.))
            .flex()
            .justify_center()
            .child(
                div()
                    .max_w(px(560.))
                    .px(px(18.))
                    .py(px(10.))
                    .rounded_full()
                    .bg(t.primary)
                    .text_color(t.on_primary)
                    .font_weight(FontWeight::MEDIUM)
                    .shadow(design_tokens::shadow(t.shadow_pop))
                    .child(text.clone()),
            ),
    )
}
