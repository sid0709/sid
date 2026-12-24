//! What stands at the foot of the field: the microphone, Send, and Stop while a run is on.

use design_tokens::{Tokens, agent, radius};
use gpui::{ClickEvent, Context, Div, Stateful, Window, div, prelude::*, px};

use crate::{chrome::KeepsPress, icons::icon, lively::Palette, locale::t};

use super::{Press, tip};

/// Whether Stop and Send are there. Send gives its place to Stop while something is `on` and the field holds nothing to
/// send; once it is `ready`, Stop is on the run's `card`, and stays beside Send while the run has none.
pub(super) fn shown(ready: bool, on: bool, card: bool) -> (bool, bool) {
    (on && !(ready && card), ready || !on)
}

/// Stop: a square of the field's colour on ink, as the Full Agent has it.
pub(super) fn stop_button<V: 'static>(
    palette: Palette,
    cx: &Context<V>,
    act: impl Fn(&mut V, Press, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    button("sid-stop")
        .debug_selector(|| "stop".into())
        .bg(tokens.primary)
        .cursor_pointer()
        .hover(move |style| style.bg(tokens.primary_hover))
        .child(div().size(px(12.)).rounded(px(3.)).bg(tokens.on_primary))
        .tooltip(tip(t("Stop Sid"), palette))
        .on_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
            // Stop comes to where Send was as the words leave: the second press of a double one was for Send.
            if event.click_count() != 2 {
                act(view, Press::Stop, window, cx);
            }
        }))
}

/// Send: ink when there is something to send; pale until then, so that it never looks pressable.
pub(super) fn send_button<V: 'static>(
    palette: Palette,
    ready: bool,
    working: bool,
    cx: &Context<V>,
    act: impl Fn(&mut V, Press, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    let help = if working {
        t("Send to Sid while it works")
    } else {
        t("Send")
    };
    button("sid-send")
        .debug_selector(|| "send".into())
        .child(icon("send", 15., palette.surface))
        .map(|button| {
            if ready {
                button
                    .bg(tokens.primary)
                    .cursor_pointer()
                    .hover(move |style| style.bg(tokens.primary_hover))
                    .on_click(cx.listener(move |view, _, window, cx| {
                        act(view, Press::Send, window, cx);
                    }))
            } else {
                button.bg(tokens.primary_disabled)
            }
        })
        .tooltip(tip(help, palette))
}

/// The microphone: a quiet button, filled and marked in amber while it listens.
pub(super) fn voice_button<V: 'static>(
    palette: Palette,
    listens: bool,
    cx: &Context<V>,
    act: impl Fn(&mut V, Press, &mut Window, &mut Context<V>) + 'static,
) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
    let color = if listens { palette.amber } else { palette.icon };
    button("sid-composer-voice")
        .debug_selector(|| "voice".into())
        .cursor_pointer()
        .keeps_press()
        .when(listens, |button| button.bg(tokens.fill_hover))
        .hover(move |style| style.bg(tokens.hover_ghost))
        .child(icon("mic", 17., color))
        .tooltip(tip(
            if listens {
                t("Stop voice input")
            } else {
                t("Start voice input")
            },
            palette,
        ))
        .on_click(cx.listener(move |view, _, window, cx| {
            act(view, Press::Voice, window, cx);
        }))
}

fn button(id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .size(agent::SEND)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(radius::button(38.))
}
