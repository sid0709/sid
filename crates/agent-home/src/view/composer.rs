//! The composer, under the conversation, as the panel's is: what the person types goes to the mission the
//! conversation shows, where the harness decides what it means, or begins a new mission when none is shown. While
//! that mission works, the field holds its Stop, where the person looks, as a chat app has it.

use crate::named::Named as _;
use design_tokens::{radius, shadow};
use gpui::{Context, Div, Focusable as _, FontWeight, SharedString, Window, div, prelude::*, px};
use sid_harness::mission::Intent;

use super::parts::hint;
use crate::{AgentHome, assets::sf_icon_w, theme::SfTheme};

pub(super) fn render(
    home: &AgentHome,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Div {
    let t = theme.t;
    let focused = home.prompt.read(cx).focus_handle(cx).is_focused(window);
    let ready = !home.prompt.read(cx).text().trim().is_empty();
    // The mission the conversation shows, while it works and can be stopped.
    let running = home
        .shown()
        .filter(|mission| mission.card.can_stop)
        .map(|mission| mission.key);
    // Whom the words go to, said under the field.
    let to = match (home.answering_question(), home.shown()) {
        (Some(question), _) => format!("Your answer to “{question}”"),
        (None, Some(mission)) if mission.card.can_stop => {
            format!("To Sid, about “{}”", mission.snapshot.title)
        }
        (None, Some(mission)) => format!("Goes on with “{}”", mission.snapshot.title),
        (None, None) => "Begins a new mission · asks before changing your things".to_owned(),
    };
    div()
        .flex_none()
        .w_full()
        .px(px(12.))
        .pt(px(8.))
        .pb(px(12.))
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .id("fa-composer")
                .named(|| "fa-composer".into())
                .min_h(px(52.))
                .pl(px(16.))
                .pr(px(6.))
                .py(px(6.))
                .flex()
                // The buttons stay at the foot as the field grows with its lines.
                .items_end()
                .gap(px(10.))
                .rounded(px(28.))
                .bg(t.card)
                .border_1()
                .border_color(if focused { t.ink } else { t.hairline_control })
                .shadow(shadow(t.shadow_field))
                .on_click(cx.listener(|home, _, window, cx| home.focus_prompt(window, cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        // A row of the field stands level with the buttons' middle.
                        .mb(px(3.))
                        .text_size(px(15.))
                        .line_height(px(22.))
                        .child(home.prompt.clone()),
                )
                .when_some(running, |field, key| {
                    // A square of the card's colour on ink, as a chat app stops what it does.
                    field.child(
                        div()
                            .id("fa-stop")
                            .named(|| "fa-stop".into())
                            .flex_none()
                            .size(px(38.))
                            .rounded(radius::button(38.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .bg(t.primary)
                            .hover(move |style| style.bg(t.primary_hover))
                            .child(div().size(px(12.)).rounded(px(3.)).bg(t.on_primary))
                            .tooltip(hint("Stop the mission", theme))
                            .on_click(cx.listener(move |home, _, _, cx| {
                                home.intend(key, Intent::Stop, cx)
                            })),
                    )
                })
                // While the mission works, the arrow comes once there is something to tell it.
                .when(running.is_none() || ready, |field| {
                    field.child(
                        div()
                            .id("fa-send")
                            .named(|| "fa-send".into())
                            .flex_none()
                            .size(px(38.))
                            .rounded(radius::button(38.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .bg(if ready { t.primary } else { t.primary_disabled })
                            .when(ready, |send| {
                                send.hover(move |style| style.bg(t.primary_hover))
                            })
                            .child(sf_icon_w("up", 18., "2.2", t.on_primary))
                            .on_click(cx.listener(|home, _, window, cx| home.submit(window, cx))),
                    )
                }),
        )
        .child(
            div()
                .px(px(6.))
                .flex()
                .items_center()
                .gap(px(8.))
                // How much the person takes part, as the panel's pill chooses it.
                .child(super::participation::chip(home, theme, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(t.ink_secondary)
                        .child(SharedString::from(to)),
                ),
        )
}
