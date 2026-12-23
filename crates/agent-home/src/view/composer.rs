//! The composer, under the conversation, as the panel's is: what the person types goes to the mission the
//! conversation shows, where the harness decides what it means, or begins a new mission when none is shown. While
//! that mission works, the field holds its Stop, where the person looks, as a chat app has it. Files that go with the
//! words stand over them: chosen with the button under the field, dropped on the panel, or pasted.

use crate::named::Named as _;
use design_tokens::{radius, shadow};
use gpui::{
    Context, Div, ExternalPaths, Focusable as _, FontWeight, SharedString, Stateful, Window, div,
    prelude::*, px,
};
use sid_harness::mission::Intent;

use super::{files::says, parts::hint};
use crate::{
    AgentHome,
    assets::sf_icon_w,
    files::{Says, tray},
    prompt::PromptPaste,
    theme::SfTheme,
};

/// What a picture pasted into the field is called.
const PASTED: &str = "Pasted picture";

pub(super) fn render(
    home: &AgentHome,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Div {
    let t = theme.t;
    let focused = home.prompt.read(cx).focus_handle(cx).is_focused(window);
    let files = tray(&home.files, theme.dark, says, cx);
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
                .flex()
                .flex_col()
                .rounded(px(28.))
                .bg(t.card)
                .border_1()
                .border_color(if focused { t.ink } else { t.hairline_control })
                .shadow(shadow(t.shadow_field))
                .group_drag_over::<ExternalPaths>(super::panel::GROUP, move |field| {
                    field.border_color(t.link)
                })
                .on_click(cx.listener(|home, _, window, cx| home.focus_prompt(window, cx)))
                // Files and pictures come in here; words that are pasted go on to the field.
                .capture_action(cx.listener(|home, _: &PromptPaste, _, cx| {
                    let taken = home
                        .files
                        .update(cx, |files, cx| files.paste(PASTED.into(), cx));
                    if taken {
                        cx.stop_propagation();
                    }
                }))
                .children(files.map(|files| div().px(px(10.)).pt(px(10.)).child(files)))
                .child(field(home, theme, cx)),
        )
        .child(under(home, theme, cx))
}

/// The words with the buttons at their end.
fn field(home: &AgentHome, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let t = theme.t;
    let files = home.files.read(cx);
    let written = !home.prompt.read(cx).text().trim().is_empty();
    // While files are looked at, or on their way with the words before, what is written waits.
    let ready = !files.is_busy() && (written || files.has_files());
    // The mission the conversation shows, while it works and can be stopped.
    let running = home
        .shown()
        .filter(|mission| mission.card.can_stop)
        .map(|mission| mission.key);
    let button = |name: &'static str| {
        div()
            .id(name)
            .named(move || name.into())
            .flex_none()
            .size(px(38.))
            .rounded(radius::button(38.))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
    };
    div()
        .w_full()
        .min_h(px(50.))
        .pl(px(16.))
        .pr(px(6.))
        .py(px(6.))
        .flex()
        // The buttons stay at the foot as the field grows with its lines.
        .items_end()
        .gap(px(10.))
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
                button("fa-stop")
                    .bg(t.primary)
                    .hover(move |style| style.bg(t.primary_hover))
                    .child(div().size(px(12.)).rounded(px(3.)).bg(t.on_primary))
                    .tooltip(hint("Stop the mission", theme))
                    .on_click(
                        cx.listener(move |home, _, _, cx| home.intend(key, Intent::Stop, cx)),
                    ),
            )
        })
        // While the mission works, the arrow comes once there is something to tell it.
        .when(running.is_none() || ready, |field| {
            field.child(
                button("fa-send")
                    .bg(if ready { t.primary } else { t.primary_disabled })
                    .when(ready, |send| {
                        send.hover(move |style| style.bg(t.primary_hover))
                    })
                    .child(sf_icon_w("up", 18., "2.2", t.on_primary))
                    .on_click(cx.listener(|home, _, window, cx| home.submit(window, cx))),
            )
        })
}

/// The line under the field: how much the person takes part, whom the words go to, and what adds files to them.
fn under(home: &AgentHome, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let to = match (home.answering_question(), home.shown()) {
        (Some(question), _) => format!("Your answer to “{question}”"),
        (None, Some(mission)) if mission.card.can_stop => {
            format!("To Sid, about “{}”", mission.snapshot.title)
        }
        (None, Some(mission)) => format!("Goes on with “{}”", mission.snapshot.title),
        (None, None) => "Begins a new mission · asks before changing your things".to_owned(),
    };
    div()
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(8.))
        // As the panel's pill chooses it.
        .child(super::participation::chip(home, theme, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::NORMAL)
                .text_color(theme.t.ink_secondary)
                .child(SharedString::from(to)),
        )
        .child(add_files(theme, cx))
}

fn add_files(theme: SfTheme, cx: &Context<AgentHome>) -> Stateful<Div> {
    let t = theme.t;
    div()
        .id("fa-add-files")
        .named(|| "fa-add-files".into())
        .flex_none()
        .size(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::button(24.))
        .cursor_pointer()
        .hover(move |style| style.bg(t.hover_ghost))
        .child(sf_icon_w("clip", 14., "1.8", t.ink_icon))
        .tooltip(hint(says(Says::Attach), theme))
        .on_click(cx.listener(|home, _, _, cx| {
            home.files.update(cx, |files, cx| files.choose(cx));
        }))
}
