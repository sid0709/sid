//! The panel's header, as the canvas draws it: the agent's mark, its name with what it sees or
//! does under it, and the buttons.

use std::time::Duration;

use design_tokens::{Fills, Tokens, agent};
use gpui::{
    Context, Div, Focusable as _, FontWeight, Rgba, SharedString, Stateful, div, prelude::*, px,
    rgb,
};

use super::super::{Entry, Sidebar};
use crate::{
    agent_settings::{
        AgentHub,
        spend::{ACTIVITY, Spend, dollars},
    },
    chrome::{KeepsPress, drag_handle},
    hint::hint,
    icons::icon,
    lively::Palette,
    locale::{phrase, t},
    window::BrowserWindow,
};

impl Sidebar {
    pub(super) fn header(
        &self,
        browser: &BrowserWindow,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let (line, color) = self.says(browser, Tokens::of(palette.dark));
        // What the OpenRouter key spent: asked again a moment after a task ends, else every two
        // minutes while the panel is drawn.
        let hub = cx.global::<AgentHub>();
        if self.spend_due.take() {
            hub.refresh_spend(true, Duration::from_secs(4));
        } else {
            hub.refresh_spend(false, Duration::ZERO);
        }
        let spend = hub.spend();
        // The header takes the window by a press, as the title bar of a window does: the mark, the
        // name and what is said under it, and the room round them and between the buttons. The
        // buttons keep their presses.
        drag_handle()
            .h(agent::HEADER_HEIGHT)
            .flex_none()
            .flex()
            .items_center()
            .gap(agent::HEADER_GAP)
            .pl(agent::HEADER_PAD_LEFT)
            .pr(agent::HEADER_PAD_RIGHT)
            .child(
                div()
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(agent::HEADER_GAP)
                    .child(design_ui::agent_mark(agent::MARK))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .line_height(px(18.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(t("Agent")),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(12.))
                                    .line_height(px(16.))
                                    .text_color(color)
                                    .child(line),
                            ),
                    ),
            )
            .when_some(spend, |row, spend| {
                row.child(
                    spend_chip(spend, self.chat_cost(), browser, palette).on_click(cx.listener(
                        |browser, _, window, cx| {
                            browser.open_url(ACTIVITY.into(), true, window, cx);
                        },
                    )),
                )
            })
            // What went wrong is most often looked for while a run is on or just after it failed,
            // so the logs can be taken at any time.
            .child(
                button(
                    "sid-download-logs",
                    "download-circle",
                    "Download logs",
                    browser,
                    palette,
                )
                .on_click(cx.listener(|browser, _, _, cx| browser.download_agent_logs(cx))),
            )
            .when(!self.has_run(), |row| {
                row.child(
                    button("sid-history", "history", "Earlier chats", browser, palette).on_click(
                        cx.listener(|browser, _, _, cx| {
                            let open = !browser.sidebar.history_open;
                            if open {
                                browser.sidebar.refresh_history();
                            }
                            browser.sidebar.history_open = open;
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    button("sid-new-chat", "compose", "New chat", browser, palette).on_click(
                        cx.listener(|browser, _, window, cx| {
                            browser.sidebar.new_chat();
                            browser
                                .sidebar
                                .input
                                .update(cx, |input, cx| input.set_text("", cx));
                            window.focus(&browser.sidebar.input.read(cx).focus_handle(cx));
                            cx.notify();
                        }),
                    ),
                )
            })
            // The panel as big as the window: the Full Agent, where the runs go on as they are.
            .child(
                button(
                    "sid-full-agent",
                    "expand",
                    "Full Agent mode",
                    browser,
                    palette,
                )
                .on_click(
                    cx.listener(|browser, _, window, cx| browser.show_full_agent(window, cx)),
                ),
            )
            .child(
                button("sid-hide", "close", "Close", browser, palette).on_click(
                    cx.listener(|browser, _, window, cx| browser.toggle_agent(window, cx)),
                ),
            )
    }

    /// What the tasks of the chat on screen cost, as their runs counted it.
    fn chat_cost(&self) -> f64 {
        self.transcript
            .iter()
            .map(|entry| match entry {
                Entry::Took { cost, .. } => *cost,
                _ => 0.,
            })
            .sum()
    }

    /// The line under the agent's name, and its colour: what a run is doing, or what it is held up
    /// by, or else what the agent sees.
    fn says(&self, browser: &BrowserWindow, tokens: Tokens) -> (SharedString, Rgba) {
        if self.has_run() {
            // The count of the task, as it runs, beside "Working". The other words are long, and
            // the count is at the end of the chat besides.
            return if self.waiting {
                (t("Needs your input").into(), tokens.waiting)
            } else if let Some(status) = &self.status {
                (status.clone().into(), tokens.waiting)
            } else {
                let working = match self.count() {
                    Some(count) => format!("{} · {count}", t("Working")),
                    None => t("Working").to_owned(),
                };
                (working.into(), tokens.ink_secondary)
            };
        }
        // The start page has no title of its own to say.
        let sees = match browser
            .tabs
            .active()
            .filter(|tab| tab.address != browser_core::NEW_TAB)
            .map(|tab| tab.label().trim())
        {
            Some(title) if !title.is_empty() => format!("{} {title}", t("Sees")),
            _ => t("Sees this tab").to_owned(),
        };
        (sees.into(), tokens.ink_secondary)
    }
}

/// What the OpenRouter key spent today, as a small chip: the amount, and "today" in a quieter ink.
/// Its hint says the week, the month, what is left of the key's limit and what this chat's tasks
/// cost; a press opens OpenRouter's list of each call.
fn spend_chip(spend: Spend, chat: f64, browser: &BrowserWindow, palette: Palette) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    let mut said = vec![
        phrase("Spent on OpenRouter today: {}", &[&dollars(spend.today)]),
        phrase(
            "This week {} · This month {}",
            &[&dollars(spend.week), &dollars(spend.month)],
        ),
    ];
    if let Some(left) = spend.left {
        said.push(phrase("{} left on this key", &[&dollars(left)]));
    }
    if chat > 0. {
        said.push(phrase("This chat: {}", &[&dollars(chat)]));
    }
    said.push(t("Opens each call and its cost on OpenRouter.").to_owned());
    let today = phrase("{} today", &[&dollars(spend.today)]);
    div()
        .id("sid-spend")
        .flex_none()
        .h(px(24.))
        .px(px(8.))
        .flex()
        .items_center()
        .rounded(px(8.))
        .bg(rgb(palette.wash))
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(rgb(palette.ink))
        .cursor_pointer()
        .hover(move |style| style.bg(fills.ghost))
        .child(today)
        .when(browser.popup.is_none(), |chip| {
            chip.tooltip(hint(
                said.join("\n"),
                browser.viewport.overlay_cell(),
                palette.dark,
            ))
        })
        .keeps_press()
}

/// A button of the header: 32 px, with its corners a little rounder than a third of it.
fn button(
    id: &'static str,
    glyph: &'static str,
    help: &'static str,
    browser: &BrowserWindow,
    palette: Palette,
) -> Stateful<Div> {
    let fills = Fills::of(palette.dark);
    div()
        .id(id)
        .flex_none()
        .size(agent::BUTTON)
        .flex()
        .items_center()
        .justify_center()
        .rounded(agent::BUTTON_RADIUS)
        .cursor_pointer()
        .hover(move |style| style.bg(fills.ghost))
        .child(icon(glyph, 16., palette.icon))
        .when(browser.popup.is_none(), |button| {
            button.tooltip(hint(t(help), browser.viewport.overlay_cell(), palette.dark))
        })
        .keeps_press()
}
