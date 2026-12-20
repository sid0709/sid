//! The start page's field, as the canvas draws it: a pane of glass 56 pt tall with 16 pt corners. With
//! Ask the agent on, it starts with Search | Ask the agent, which decide what Return does with what is
//! typed: search or go to it, or give it to the agent. Once something is typed, a dark button at its
//! end does what Return does.

use design_tokens::Tokens;
use gpui::{Context, Div, Focusable as _, FontWeight, MouseButton, div, prelude::*, px};

use super::{Look, css_shadow};
use crate::{icons::icon, locale::t, window::BrowserWindow};

/// The field's words before anything is typed, as it searches and as it asks.
pub(crate) const SEARCH_HINT: &str = "Search or enter an address";
pub(crate) const ASK_HINT: &str = "Ask the agent, or give it a task";

pub(super) fn render(
    browser: &BrowserWindow,
    look: Look,
    room: f32,
    cx: &Context<BrowserWindow>,
) -> Div {
    let asks = browser.start_offers_agent();
    let asking = browser.start_asks_agent();
    let typed = !browser.home_search.read(cx).text().trim().is_empty();
    div()
        .w(px(room.min(680.)))
        .h(px(56.))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(10.))
        .pl(px(if asks { 8. } else { 18. }))
        .pr(px(8.))
        .rounded(px(16.))
        .bg(look.glass)
        .border_1()
        .border_color(look.rim)
        .shadow(look.field_lift())
        .text_size(px(16.))
        .line_height(px(20.))
        .text_color(look.tk.ink)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|view, _, window, cx| {
                window.focus(&view.home_search.read(cx).focus_handle(cx));
                cx.notify();
            }),
        )
        .when(asks, |field| field.child(modes(asking, look, cx)))
        .when(!asks, |field| {
            field.child(icon(
                "search",
                15.,
                crate::chrome::plain(look.tk.ink_tertiary),
            ))
        })
        .child(div().flex_1().min_w_0().child(browser.home_search.clone()))
        .when(typed, |field| field.child(go(asking, look, cx)))
}

/// Search | Ask the agent: a tray of the ink's wash, the chosen one white and lifted.
fn modes(asking: bool, look: Look, cx: &Context<BrowserWindow>) -> Div {
    div()
        .flex_none()
        .h(px(40.))
        .p(px(3.))
        .flex()
        .gap(px(2.))
        .rounded(px(8.))
        .bg(look.tray)
        .child(mode(false, !asking, look, cx))
        .child(mode(true, asking, look, cx))
}

fn mode(ask: bool, chosen: bool, look: Look, cx: &Context<BrowserWindow>) -> impl IntoElement {
    let tk: Tokens = look.tk;
    div()
        .id(("start-mode", usize::from(ask)))
        .h(px(34.))
        .pl(px(9.))
        .pr(px(11.))
        .flex()
        .items_center()
        .gap(px(7.))
        .rounded(px(5.))
        .text_size(px(13.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .when(chosen, |mode| {
            mode.bg(tk.card)
                .shadow(vec![css_shadow(look.lift_chip, 1., 2., 0.)])
                .text_color(tk.ink)
        })
        .when(!chosen, |mode| mode.text_color(tk.ink_secondary))
        .child(if ask {
            design_ui::agent_mark(px(17.)).into_any_element()
        } else {
            icon(
                "search",
                15.,
                crate::chrome::plain(if chosen { tk.ink } else { tk.ink_secondary }),
            )
            .into_any_element()
        })
        .child(t(if ask { "Ask the agent" } else { "Search" }))
        .on_click(cx.listener(move |view, _, window, cx| {
            view.set_start_ask(ask, cx);
            window.focus(&view.home_search.read(cx).focus_handle(cx));
        }))
}

/// The button that does what Return does, once something is typed: ink, with a white arrow.
fn go(asking: bool, look: Look, cx: &Context<BrowserWindow>) -> impl IntoElement {
    div()
        .id("start-go")
        .flex_none()
        .size(px(40.))
        .rounded(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .bg(look.tk.ink)
        .cursor_pointer()
        .child(icon(
            "arrow-forward",
            16.,
            crate::chrome::plain(look.tk.card),
        ))
        .on_click(cx.listener(move |view, _, window, cx| {
            if asking {
                view.ask_from_start(window, cx);
            } else {
                view.submit_start(window, cx);
            }
        }))
}
