//! What stands in the chat in place of a run when there is no model key: what to do, the task
//! that waits and where keys come from. Once a key is there, the task can be sent from here.

use gpui::{Context, Div, FontWeight, Stateful, div, prelude::*, px, rgb};

use super::composer::symbol;
use crate::{
    icons::icon,
    lively::{ACCENT, Palette},
    locale::t,
    window::BrowserWindow,
};

const KEYS_PAGE: &str = "https://openrouter.ai/keys";

/// The card of the `index`th line of the chat. `ready` once there is a key, and `busy` while a
/// run is on, when the task cannot be started.
pub(super) fn key_card(
    index: usize,
    task: &str,
    ready: bool,
    busy: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let badge = div()
        .size(px(36.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(palette.faded(palette.accent_ink(), if palette.dark { 0.2 } else { 0.12 }))
        .child(icon("key-fill", 22., palette.accent_ink()));
    let head = div().flex().items_center().gap(px(10.)).child(badge).child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(14.))
                    .line_height(px(17.))
                    .font_weight(FontWeight::BOLD)
                    .child(if ready {
                        t("Your model key is in")
                    } else {
                        t("Add a model key to start")
                    }),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .line_height(px(16.))
                    .text_color(rgb(palette.muted))
                    .child(t(
                        "Sid runs on your OpenRouter or OpenAI key, or on your Claude or ChatGPT plan.",
                    )),
            ),
    );
    let waiting = (!task.is_empty()).then(|| {
        div()
            .flex()
            .gap(px(6.))
            .px(px(12.))
            .py(px(9.))
            .rounded(px(12.))
            .bg(palette.faded(palette.wash, 0.6))
            .text_size(px(13.))
            .line_height(px(16.))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(palette.muted))
                    .child(t("Waiting:")),
            )
            .child(div().min_w_0().truncate().child(super::first_line(task)))
    });
    let link = div()
        .id(("sid-where-keys", index))
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .active(|style| style.opacity(0.6))
        .child(div().underline().child(t("Where keys come from")))
        .child(symbol("arrow-up-right-bold", 11., 9., palette.ink))
        .on_click(
            cx.listener(|view, _, window, cx| view.open_url(KEYS_PAGE.into(), true, window, cx)),
        );
    let button = if ready && !task.is_empty() {
        let task = task.to_owned();
        pill(
            ("sid-start-task", index),
            t("Start the task"),
            !busy,
            palette,
        )
        .when(!busy, |button| {
            button.on_click(cx.listener(move |view, _, window, cx| {
                view.start_waiting_task(task.clone(), window, cx)
            }))
        })
    } else {
        pill(("sid-add-key", index), t("Add a key…"), true, palette)
            .on_click(cx.listener(|view, _, window, cx| view.open_agent_settings(window, cx)))
    };
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(13.))
        .rounded(px(14.))
        .border_1()
        .border_color(rgb(palette.line))
        .bg(rgb(palette.surface))
        .shadow(palette.raised_lift())
        .child(head)
        .children(waiting)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(link)
                .child(div().flex_1())
                .child(button),
        )
}

/// The one button to press: Sid's blue on its shadow, flat grey while it cannot be pressed.
fn pill(
    id: (&'static str, usize),
    label: &'static str,
    enabled: bool,
    palette: Palette,
) -> Stateful<Div> {
    let pill = div()
        .id(id)
        .h(px(40.))
        .flex_none()
        .flex()
        .items_center()
        .px(px(20.))
        .rounded_full()
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label);
    if enabled {
        pill.bg(rgb(ACCENT))
            .text_color(rgb(0xffffff))
            .shadow(palette.button_lift(ACCENT, 0.30))
            .cursor_pointer()
            .active(|style| style.opacity(0.85))
    } else {
        pill.bg(rgb(palette.hover()))
            .text_color(rgb(palette.tertiary()))
    }
}
