use design_tokens::{Tokens, agent, radius, shadow};
use gpui::{
    Context, Div, Focusable as _, FontWeight, MouseButton, Window, div, prelude::*, px, relative,
    rgb,
};

use crate::{
    chrome::{KeepsPress, drag_under},
    icons::site_tone,
    lively::{DARK, LIGHT, Palette},
    window::BrowserWindow,
};

pub(super) mod choice;
mod header;
mod parts;
mod spend;

use super::{
    Entry, Sidebar, ask,
    copy::copy_button,
    key_card::key_card,
    timer::{live_row, took_row},
    words::{CopyWords, SelectAllWords, Words},
};
pub(super) use parts::text_button;
use parts::{activity, suggestion};

/// The letter and the tone of the tile that stands for the site an address is of.
fn site_letter(address: &str, dark: bool) -> (String, design_tokens::Tone) {
    let (letter, tone) = site_tone(address, dark);
    (letter.to_string(), tone)
}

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
            panel
                .child(
                    div()
                        .id("sid-flow")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .track_scroll(&self.scroll)
                        .px(agent::FLOW_PAD_X)
                        .pt(agent::FLOW_PAD_TOP)
                        .pb(agent::FLOW_PAD_BOTTOM)
                        .child(self.content(browser, expanded, palette, cx)),
                )
                .child(self.composer(browser, expanded, palette, window, cx))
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
        if self.history_open {
            panel = panel.child(self.history_menu(palette, cx));
        }
        // The box slides in with the panel's width; the card in it keeps its own, with the room
        // round it that the box is kept as big as for its shadow. A handle lies under all of it:
        // the room, and every place in the card that holds nothing, move the window. The words,
        // the field, the cards and the buttons keep their presses.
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
                    .child(drag_under())
                    .child(panel),
            )
    }

    fn content(
        &self,
        browser: &BrowserWindow,
        expanded: f32,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let vault = browser.keeps_vault();
        // What a card's words and buttons have: the panel's width less its margins and theirs.
        let inner = expanded - CARD_INSET;
        self.words.begin();
        // The words can be selected by dragging across them. Once a press has been on them they
        // have the keyboard, and a copy takes what is selected.
        let flow = div()
            .flex()
            .flex_col()
            .gap(agent::FLOW_GAP)
            .key_context("SidWords")
            .track_focus(self.words.focus())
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
            );
        let tokens = Tokens::of(palette.dark);
        if self.transcript.is_empty() {
            let goals = [
                (
                    "star",
                    crate::locale::t("Find the best-reviewed option on this page and explain why."),
                ),
                (
                    "compose",
                    crate::locale::t(
                        "Fill in this form with placeholder details and stop before submitting.",
                    ),
                ),
                (
                    "document",
                    crate::locale::t("Summarize the key facts on this page."),
                ),
            ];
            return flow
                .child(
                    div()
                        .keeps_press()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .px(px(2.))
                        .pt(px(6.))
                        .pb(px(2.))
                        .child(
                            div()
                                .text_size(px(20.))
                                .line_height(px(28.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(crate::locale::t("What should I do in this tab?")),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .line_height(px(20.))
                                .text_color(tokens.ink_secondary)
                                .child(crate::locale::t(
                                    "Watch Sid work on the page and stop it anytime.",
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .children(goals.into_iter().enumerate().map(|(index, (glyph, goal))| {
                            suggestion(("sid-suggestion", index).into(), glyph, goal, palette)
                                .on_click(cx.listener(move |browser, _, window, cx| {
                                    browser
                                        .sidebar
                                        .input
                                        .update(cx, |input, cx| input.set_text(goal, cx));
                                    window.focus(&browser.sidebar.input.read(cx).focus_handle(cx));
                                }))
                        }))
                        // The browsing history is asked with `@history`, as the History page asks it.
                        .when(!browser.kind.is_private(), |list| {
                            list.child(
                                suggestion(
                                    "sid-suggestion-history".into(),
                                    "history",
                                    crate::locale::t(
                                        "Find a page you visited before: start with @history",
                                    ),
                                    palette,
                                )
                                .on_click(cx.listener(
                                    |browser, _, window, cx| {
                                        browser.sidebar.input.update(cx, |input, cx| {
                                            input.set_text("@history ", cx)
                                        });
                                        window.focus(
                                            &browser.sidebar.input.read(cx).focus_handle(cx),
                                        );
                                    },
                                )),
                            )
                        }),
                );
        }

        let mut flow =
            flow.children(self.transcript.iter().enumerate().map(|(index, entry)| {
                match entry {
                    // What the person said: a bubble at the right, which takes as much of the width as
                    // its words need, up to most of it.
                    Entry::User(message) => div()
                        .flex()
                        .flex_col()
                        .items_end()
                        .gap(px(2.))
                        .child(
                            div()
                                .keeps_press()
                                .max_w(relative(agent::BUBBLE_MAX))
                                .px(px(14.))
                                .py(px(9.))
                                .rounded(agent::BUBBLE_RADIUS)
                                .bg(tokens.fill_track)
                                .text_size(px(14.))
                                .line_height(px(20.))
                                .child(self.words.text(message.clone())),
                        )
                        .child(copy_button(index, self.copied(index), palette, cx)),
                    // What the agent said: its mark, and the words as it wrote them.
                    Entry::Reply(message) => div()
                        .flex()
                        .gap(agent::REPLY_GAP)
                        .child(
                            div()
                                .flex_none()
                                .mt(px(1.))
                                .child(design_ui::agent_mark(agent::REPLY_MARK)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap(px(4.))
                                .child(self.words.answer(message, palette, Words::opener(cx)))
                                .child(div().flex().child(copy_button(
                                    index,
                                    self.copied(index),
                                    palette,
                                    cx,
                                ))),
                        ),
                    Entry::Took { millis, how, cost } => took_row(
                        palette,
                        std::time::Duration::from_millis(*millis),
                        *how,
                        *cost,
                    ),
                    // The pages an answer drew on, as small buttons with the first letter of each site.
                    Entry::Sources(sources) => div().flex().flex_wrap().gap(px(6.)).children(
                        sources.iter().enumerate().map(|(index, (label, address))| {
                            let (letter, tile) = site_letter(address, palette.dark);
                            let address = address.clone();
                            div()
                                .id(("answer-source", index))
                                .keeps_press()
                                .max_w_full()
                                .h(px(26.))
                                .pl(px(5.))
                                .pr(px(10.))
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .rounded(radius::button(26.))
                                .border_1()
                                .border_color(tokens.hairline_control)
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .cursor_pointer()
                                .hover(move |style| style.bg(tokens.hover_ghost))
                                .child(
                                    div()
                                        .flex_none()
                                        .size(px(15.))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .rounded(px(4.))
                                        .bg(tile.tray)
                                        .text_color(tile.ink)
                                        .text_size(px(9.))
                                        .line_height(px(9.))
                                        .font_weight(FontWeight::BOLD)
                                        .child(letter),
                                )
                                .child(div().min_w_0().truncate().child(label.clone()))
                                .on_click(cx.listener(move |view, _, window, cx| {
                                    view.open_url(address.clone(), true, window, cx)
                                }))
                        }),
                    ),
                    Entry::Picture(picture) => {
                        let address = url::Url::from_file_path(&picture.path).ok();
                        div().child(
                            div()
                                .id(gpui::SharedString::from(picture.path.display().to_string()))
                                .keeps_press()
                                .child(
                                    gpui::img(picture.image.clone())
                                        .w_full()
                                        .max_h(px(300.))
                                        .object_fit(gpui::ObjectFit::Contain),
                                )
                                .when_some(address, |image, address| {
                                    image
                                        .cursor_pointer()
                                        .on_click(move |_, _, cx| cx.open_url(address.as_str()))
                                }),
                        )
                    }
                    Entry::Activity(message) => activity(palette, self.words.text(message.clone())),
                    Entry::Note { text, detail } => {
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(activity(palette, self.words.text(text.clone())))
                            .when(!detail.is_empty(), |note| {
                                note.child(
                                    div()
                                        .pl(px(14.))
                                        .text_size(px(12.))
                                        .line_height(px(17.))
                                        .text_color(rgb(palette.muted))
                                        .children(detail.lines().map(|line| {
                                            div().child(self.words.text(line.to_owned()))
                                        })),
                                )
                            })
                    }
                    Entry::Draft(draft) => draft.card(
                        index,
                        palette,
                        !self.has_run(),
                        &self.words,
                        self.copied(index),
                        cx,
                    ),
                    Entry::NeedsKey { task } => {
                        key_card(index, task, self.has_key, self.has_run(), palette, cx)
                    }
                    Entry::Ask(ask) => ask.render(palette, vault, self.run.is_some(), inner, cx),
                    Entry::Offer(offer) => offer.render(palette, cx),
                    Entry::Fact(fact) => fact.render(palette, vault, self.working(), cx),
                    Entry::Remembered(memories) => {
                        super::ask::remembered(memories, index, palette, cx)
                    }
                }
            }));
        for question in &self.questions {
            let id = &question.id;
            if question.needs_decision() {
                let controls = [
                    (
                        format!("{id}-yes"),
                        if question.tool {
                            crate::locale::t("Allow this call")
                        } else {
                            crate::locale::t("Allow for this task")
                        }
                        .to_owned(),
                        Some(true),
                    ),
                    (
                        format!("{id}-no"),
                        crate::locale::t("Don’t allow").to_owned(),
                        Some(false),
                    ),
                ];
                flow = flow.child(
                    ask::card(palette, true)
                        .child(ask::kind("shield", crate::locale::t("Permission"), palette))
                        .child(ask::question(question.text.clone(), palette.ink))
                        .child(div().flex().flex_wrap().gap(px(8.)).children(
                            controls.into_iter().map(|(key, answer, allow)| {
                                let id = id.clone();
                                let text = answer.clone();
                                ask::pill(
                                    gpui::SharedString::from(key),
                                    answer,
                                    allow == Some(true),
                                    36.,
                                    None,
                                    true,
                                    palette,
                                )
                                .on_click(cx.listener(
                                    move |browser, _, _, cx| {
                                        browser.answer_agent(&id, text.clone(), allow, cx);
                                    },
                                ))
                            }),
                        )),
                );
            } else {
                // The card both views draw: the run's answers, the one it recommends first, and
                // the person's own words.
                let typing = self.answering.as_deref() == Some(id.as_str());
                flow = flow.child(
                    ask::card(palette, true).child(choice::card(question, typing, palette, cx)),
                );
            }
        }
        if let Some(length) = self.timer.elapsed().filter(|_| self.timer.running()) {
            flow = flow.child(live_row(palette, length));
        }
        if self.waiting && !self.awaiting && self.questions.is_empty() {
            flow = flow.child(
                text_button(
                    "sid-resume".into(),
                    crate::locale::t("Continue").into(),
                    palette,
                )
                .on_click(cx.listener(|browser, _, _, cx| {
                    browser.act_on_mission(sid_harness::mission::Intent::Continue, cx);
                })),
            );
        }
        // The person's hand on the run's tab (docs/full-agent-harness.md §11 W4b): they take it
        // over while the run works, and give it back once they are done with the page.
        let mission = self.missions.snapshot(&self.mission);
        if mission.is_some_and(|mission| mission.taken) {
            flow = flow.child(
                text_button(
                    "sid-give-back".into(),
                    crate::locale::t("Give back to Sid").into(),
                    palette,
                )
                .on_click(cx.listener(|browser, _, _, cx| {
                    browser.act_on_mission(sid_harness::mission::Intent::GiveBack, cx);
                })),
            );
        } else if self.run.is_some() && mission.is_some_and(|mission| mission.can_take_over()) {
            flow = flow.child(
                text_button(
                    "sid-take-over".into(),
                    crate::locale::t("Take over").into(),
                    palette,
                )
                .on_click(cx.listener(|browser, _, window, cx| browser.take_over(window, cx))),
            );
        }
        flow
    }
}
