//! The agent's panel (docs/full-agent-harness.md), as the canvas has it in Full Agent: the same card the
//! browser's side has, 420 wide. Its header says whom it is about and goes back to the side; the conversation of the
//! mission shown fills it, with the run's card after the person's first words; the composer is at its foot. Before
//! any mission is shown, it says what it is for.

use design_tokens::full;
use gpui::{
    Context, Div, ExternalPaths, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px,
};

use super::{
    chat, composer,
    parts::{panel, round, sid},
};
use crate::{AgentHome, named::Named as _, theme::SfTheme};

/// The panel as a group of elements: its composer shows that files held over the panel go into it.
pub(super) const GROUP: &str = "fa-panel";

pub(super) fn render(
    home: &AgentHome,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Div {
    panel(theme)
        .named(|| "fa-panel".into())
        .group(GROUP)
        .w(full::PANEL_WIDTH)
        .flex_1()
        .min_h_0()
        // Files dropped on the conversation are for it. Beside the panel they are the window's, which opens them.
        .on_drop(cx.listener(|home, dropped: &ExternalPaths, window, cx| {
            let paths = dropped.paths().to_vec();
            home.files.update(cx, |files, cx| files.take_files(paths, cx));
            home.focus_prompt(window, cx);
        }))
        .child(top(home, theme, cx))
        .child(flow(home, theme, window, cx))
        .child(composer::render(home, theme, window, cx))
}

/// The header: the mark, what the panel is about, and the way back to the side.
fn top(home: &AgentHome, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let context = match home.shown() {
        Some(mission) => mission.snapshot.title.clone(),
        None => "Works in your tabs · asks before changing your things".to_owned(),
    };
    div()
        .flex_none()
        .h(px(52.))
        .pl(px(14.))
        .pr(px(8.))
        .flex()
        .items_center()
        .gap(px(10.))
        .child(sid(28.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .justify_center()
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Agent"),
                )
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(theme.ink2)
                        .child(SharedString::from(context)),
                ),
        )
        .child(round(
            "fa-side",
            "shrink",
            "Back to the sidebar",
            theme,
            cx.listener(|home, _, window, cx| home.request_browser_mode(window, cx)),
        ))
}

/// What the person and the agent said, scrolled; the first words of the mission have its run after them.
fn flow(
    home: &AgentHome,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let body = div()
        .id(("fa-chat", home.shown_key().unwrap_or(0)))
        .named(|| "fa-chat".into())
        .track_scroll(&home.chat_scroll)
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .px(px(14.))
        .pt(px(16.))
        .pb(px(12.))
        .flex()
        .flex_col()
        .gap(px(14.));
    match home.shown() {
        Some(mission) => body.children(chat::entries(home, mission, theme, window, cx)),
        None => body.child(empty(theme)),
    }
}

/// What the panel is for, before there is a mission.
fn empty(theme: SfTheme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .pt(px(4.))
        .child(
            div()
                .text_size(px(20.))
                .line_height(px(28.))
                .font_weight(FontWeight::SEMIBOLD)
                .child("Hand me a task, or ask me something."),
        )
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(20.))
                .text_color(theme.ink2)
                .child("I work in your tabs, one mission at a time, and ask before I change anything. Each mission is on the row under the page."),
        )
}
