use design_tokens::{Tokens, agent, shadow};
use gpui::{Context, Div, MouseButton, Window, div, prelude::*, px};

use crate::{
    chrome::{KeepsPress, popup::Popup},
    lively::{DARK, LIGHT, Palette},
    window::BrowserWindow,
};

pub(super) mod choice;
mod controls;
mod empty;
mod entries;
mod header;
mod more;
mod parts;
mod questions;
mod spend;
#[cfg(test)]
pub(super) mod stage;

pub(super) use entries::site_tile;

use super::{
    Sidebar,
    composer::takes_files,
    run_card::Shown,
    words::{CopyWords, SelectAllWords},
};

/// What of the panel's width a card of the chat leaves to its margins, edges and padding.
const CARD_INSET: f32 = 72.;

impl Sidebar {
    pub(crate) fn render(
        &self,
        browser: &BrowserWindow,
        width: f32,
        expanded: f32,
        left: bool,
        window: &Window,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let palette = if browser.is_light() { LIGHT } else { DARK };
        let tokens = Tokens::of(palette.dark);
        let mut panel = div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(agent::RADIUS)
            .bg(tokens.card)
            .text_color(tokens.ink)
            .shadow(shadow(tokens.pane_edge))
            .child(self.header(browser, palette, cx))
            .child(self.tools_row(palette, cx));
        panel = if self.tool == super::tools::SideTool::Chat {
            let (content, card) = self.content(browser, expanded, palette, cx);
            panel
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_h_0()
                        .child(
                            div()
                                .id("sid-flow")
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(self.scroll.drawn(self.transcript.is_empty()))
                                .on_scroll_wheel(cx.listener(|browser, _, _, _| {
                                    browser.sidebar.scroll.moved();
                                }))
                                .px(agent::FLOW_PAD_X)
                                .pt(agent::FLOW_PAD_TOP)
                                .pb(agent::FLOW_PAD_BOTTOM)
                                .child(content),
                        )
                        .child(self.scroll.bar(tokens.ink_secondary)),
                )
                .child(self.composer(browser, card, palette, window, cx))
                .map(|panel| takes_files(panel, &self.tray, &self.input))
        } else {
            panel.child(
                div()
                    .id("sid-tool")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(agent::FLOW_PAD_X)
                    .pt(agent::FLOW_PAD_TOP)
                    .pb(agent::FLOW_PAD_BOTTOM)
                    .child(self.tool_list(browser, palette, cx).keeps_press()),
            )
        };
        if browser.popup == Some(Popup::SidMore) {
            panel = panel.child(self.more_menu(palette, cx));
        } else if self.history_open {
            panel = panel.child(self.history_menu(palette, cx));
        }
        // The box slides in with the panel's width; the card in it keeps its own, with the room
        // round it that the box is kept as big as for its shadow. Nothing in it moves the window:
        // a drag here selects words.
        div()
            .flex_none()
            .w(px(width))
            .relative()
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .w(px(expanded))
                    .when(left, |panel| panel.right_0())
                    .when(!left, |panel| panel.left_0())
                    .p(agent::ROOM)
                    .child(panel),
            )
    }

    /// What the chat shows, and whether a card stands in it for the run that is on.
    fn content(
        &self,
        browser: &BrowserWindow,
        expanded: f32,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> (Div, bool) {
        let vault = browser.keeps_vault();
        // What a card's words and buttons have: the panel's width less its margins and theirs.
        let inner = expanded - CARD_INSET;
        self.words.begin();
        if self.transcript.is_empty() {
            return (self.empty_chat(self.flow(cx), browser, palette, cx), false);
        }
        let chat = || {
            let (flow, shown) = self.record(self.flow(cx), browser, vault, inner, palette, cx);
            let flow = self.open_questions(flow, palette, cx);
            // A task that is no run of the record has its count and its buttons at the end of the chat.
            let flow = if shown == Shown::Nothing {
                self.run_controls(flow, palette, cx)
            } else {
                flow
            };
            let flow = self.offer_continue(flow, palette, cx);
            (flow, shown == Shown::Card)
        };
        let drawn = chat();
        if !self.words.follow() {
            return drawn;
        }
        // What is selected stands elsewhere among the words now: they are made again, marked there.
        self.words.begin();
        chat()
    }

    /// What the chat's words stand in. They can be selected by dragging across them. Once a press
    /// has been on them they have the keyboard, and a copy takes what is selected.
    fn flow(&self, cx: &Context<BrowserWindow>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(agent::FLOW_GAP)
            .key_context("SidWords")
            .track_focus(self.words.focus())
            // What is pressed for itself says so again at each press.
            .capture_any_mouse_down(|_, _, _| crate::window::drag::forget())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|browser, event, window, cx| browser.press_words(event, window, cx)),
            )
            .on_mouse_move(cx.listener(|browser, event, _, cx| browser.drag_words(event, cx)))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|browser, _, _, _| browser.release_words()),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|browser, _, _, _| browser.release_words()),
            )
            .on_action(cx.listener(|browser, _: &CopyWords, _, cx| browser.sidebar.words.copy(cx)))
            .on_action(cx.listener(|browser, _: &SelectAllWords, _, cx| {
                browser.sidebar.words.select_all();
                cx.notify();
            }))
            // The Edit menu's Copy and Select All, which go to what has the keyboard.
            .on_action(cx.listener(|browser, _: &crate::address_bar::Copy, _, cx| {
                browser.sidebar.words.copy(cx)
            }))
            .on_action(
                cx.listener(|browser, _: &crate::address_bar::SelectAll, _, cx| {
                    browser.sidebar.words.select_all();
                    cx.notify();
                }),
            )
    }
}
