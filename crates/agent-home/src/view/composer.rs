//! The composer, under the conversation: what the person types goes to the mission the conversation shows, where
//! the harness decides what it means, or begins a new mission when none is shown. In the first state it sits under
//! Sid with a few ways to begin.

use crate::named::Named as _;
use gpui::{Context, Div, Focusable as _, IntoElement, SharedString, Window, div, prelude::*, px};

use crate::{AgentHome, assets::sf_icon_w, theme::SfTheme};

/// A few ways to begin, in the first state: the first two are sent as they are, the last is finished by the person.
const STARTERS: [(&str, bool); 3] = [
    ("What can you do?", true),
    ("Summarize this morning’s news", true),
    ("Remind me to ", false),
];

pub(super) fn render(
    home: &AgentHome,
    first: bool,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Div {
    let focused = home.prompt.read(cx).focus_handle(cx).is_focused(window);
    // Whom the words go to, said under the field while the field is empty of it.
    let to = match (home.answering_question(), home.shown()) {
        (Some(question), _) => Some(format!("Your answer to “{question}”")),
        (None, Some(mission)) if mission.card.can_stop => {
            Some(format!("To Sid, about “{}”", mission.snapshot.title))
        }
        (None, Some(mission)) => Some(format!("Goes on with “{}”", mission.snapshot.title)),
        (None, None) if !first => Some("A new mission".to_owned()),
        (None, None) => None,
    };
    let mut shadow = theme.panel_shadow();
    if focused {
        shadow.push(theme.ring(theme.accs, 4.0));
    }
    div()
        .flex_none()
        .w_full()
        .when(first, |composer| composer.max_w(px(640.)).mx_auto())
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .id("fa-composer")
                .h(px(60.))
                .pl(px(22.))
                .pr(px(8.))
                .flex()
                .items_center()
                .gap(px(10.))
                .rounded_full()
                .bg(theme.card)
                .border_1()
                .border_color(if focused { theme.acc } else { theme.hair2 })
                .shadow(shadow)
                .on_click(cx.listener(|home, _, window, cx| home.focus_prompt(window, cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(px(16.))
                        .child(home.prompt.clone()),
                )
                .child(
                    div()
                        .id("fa-send")
                        .named(|| "fa-send".into())
                        .flex_none()
                        .size(px(44.))
                        .rounded_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .cursor_pointer()
                        .bg(theme.acc)
                        .shadow(vec![theme.glow(8.0, 18.0, 0.45)])
                        .hover(|style| style.opacity(0.9))
                        .child(sf_icon_w("up", 20., "2.2", theme.on))
                        .on_click(cx.listener(|home, _, window, cx| home.submit(window, cx))),
                ),
        )
        .children(to.map(|words| {
            div()
                .px(px(22.))
                .text_size(px(12.5))
                .text_color(theme.ink3)
                .truncate()
                .child(SharedString::from(words))
        }))
}

/// The ways to begin, under the composer in the first state.
pub(super) fn starters(theme: SfTheme, cx: &Context<AgentHome>) -> impl IntoElement {
    div()
        .flex_none()
        .flex()
        .flex_wrap()
        .justify_center()
        .gap(px(8.))
        .children(
            STARTERS
                .into_iter()
                .enumerate()
                .map(|(at, (words, whole))| {
                    div()
                        .id(("fa-starter", at))
                        .named(move || format!("fa-starter-{at}"))
                        .h(px(36.))
                        .px(px(14.))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .border_1()
                        .border_color(theme.hair2)
                        .text_size(px(13.5))
                        .text_color(theme.ink2)
                        .cursor_pointer()
                        .hover(move |style| style.bg(theme.raise))
                        .child(if whole {
                            words.to_owned()
                        } else {
                            format!("{}…", words.trim_end())
                        })
                        .on_click(cx.listener(move |home, _, window, cx| {
                            if whole {
                                home.start(words, cx);
                            } else {
                                home.prepare_for(words.to_owned(), window, cx);
                            }
                        }))
                }),
        )
}
