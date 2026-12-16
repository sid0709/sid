//! Full Agent's screen (docs/full-agent-harness.md §12.4): the top bar; Today, which folds away, on the left; the
//! board, the conversation and the composer in the middle; Missions, which folds away, on the right. The first
//! state shows the board and the composer alone.

mod asks;
mod chat;
mod composer;
mod mission_card;
mod missions;
mod parts;
mod stage;
mod today;
mod top_bar;

use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, Window, div, prelude::*, px, relative,
};

use crate::{AgentHome, paint, prompt::PromptSubmit, theme::SfTheme};

/// The widths of the side panels, and the room round the columns.
const LEFT: f32 = 320.0;
const RIGHT: f32 = 340.0;
const PAD: f32 = 24.0;

pub(crate) fn render(
    home: &mut AgentHome,
    window: &mut Window,
    cx: &mut Context<AgentHome>,
) -> impl IntoElement {
    #[cfg(test)]
    crate::named::begin();
    let width = window.viewport_size().width.to_f64() as f32;
    home.settle(width, cx);
    home.follow_motion();
    if home.sliding() {
        window.request_animation_frame();
    }
    home.breathe(cx);
    let theme = home.theme();
    let now = home.motion_ms();
    let (left, right) = (home.panel_shown(&home.left), home.panel_shown(&home.right));
    let today = (left > 0.001).then(|| today::render(home, theme, cx).into_any_element());
    let missions = (right > 0.001).then(|| missions::render(home, theme, cx).into_any_element());
    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(theme.bg)
        .text_color(theme.ink)
        .font_family(".SystemUIFont")
        .text_size(px(14.))
        .line_height(relative(1.45))
        .on_action(cx.listener(|home, _: &PromptSubmit, window, cx| home.submit(window, cx)))
        .child(paint::ground(now, home.calm, theme))
        .child(top_bar::render(home, width, theme, window, cx))
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .flex()
                .px(px(PAD))
                .pb(px(PAD))
                .child(side(LEFT, true, left, today))
                .child(center(home, theme, window, cx))
                .child(side(RIGHT, false, right, missions)),
        )
        .children(note(home, theme))
}

/// A side panel's place: as wide as the panel is open, with the panel itself at its full width inside, so that it
/// slides in from its edge and its lines do not move while it does.
fn side(width: f32, left: bool, shown: f32, panel: Option<AnyElement>) -> Div {
    let place = div()
        .relative()
        .flex_none()
        .h_full()
        .w(px((width + paint::GAP) * shown))
        .overflow_hidden()
        .opacity(shown);
    let Some(panel) = panel else {
        return place;
    };
    let inner = div().absolute().top_0().bottom_0().w(px(width));
    place.child(
        if left {
            inner.right(px(paint::GAP))
        } else {
            inner.left(px(paint::GAP))
        }
        .child(panel),
    )
}

/// The middle: the board with its bar, the conversation and the composer. Alone on the screen, in the first state,
/// the board and the composer sit together in the middle of it.
fn center(home: &AgentHome, theme: SfTheme, window: &Window, cx: &Context<AgentHome>) -> Div {
    let quiet = home.quiet();
    let column = div()
        .relative()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .gap(px(14.));
    if quiet {
        return column
            .justify_center()
            .pb(px(64.))
            .child(stage::render(home, true, theme, cx))
            .child(composer::render(home, true, theme, window, cx))
            .child(composer::starters(theme, cx));
    }
    column
        .child(stage::bar(home, theme, cx))
        .child(if home.folded {
            stage::strip(home, theme)
        } else {
            stage::render(home, false, theme, cx)
        })
        .children(chat::render(home, theme, window, cx))
        .child(composer::render(home, false, theme, window, cx))
}

/// A note for the person, for a moment, over the bottom of the screen.
fn note(home: &AgentHome, theme: SfTheme) -> Option<Div> {
    let (text, _) = home.note.as_ref()?;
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
                    .bg(theme.ink)
                    .text_color(theme.bg)
                    .font_weight(FontWeight::MEDIUM)
                    .shadow(theme.panel_shadow())
                    .child(text.clone()),
            ),
    )
}
