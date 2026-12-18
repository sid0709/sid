use gpui::{
    Context, Div, Focusable as _, FontWeight, MouseButton, Window, div, prelude::*, px, rgb, rgba,
};

use crate::{
    chrome::drag_handle,
    icons::{icon, mark},
    lively::{ACCENT, DARK, LIGHT, Palette},
    window::BrowserWindow,
};

pub(super) mod choice;
mod parts;

use super::{
    Entry, Sidebar,
    copy::copy_button,
    key_card::key_card,
    timer::{live_row, took_row},
    words::{CopyWords, SelectAllWords, Words},
};
pub(super) use parts::text_button;
use parts::{activity, glyph_button};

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
        let mut panel = palette
            .card()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .text_color(rgb(palette.ink))
            .shadow(palette.panel_lift())
            .child(self.header(palette, cx))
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
                        .px(px(16.))
                        .py(px(10.))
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
                    .px(px(12.))
                    .py(px(6.))
                    .child(self.tool_list(browser, palette, cx)),
            )
        };
        if self.history_open {
            panel = panel.child(self.history_menu(palette, cx));
        }
        div()
            .flex_none()
            .w(px(width))
            .h_full()
            .relative()
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .w(px(expanded))
                    .when(left, |panel| panel.right_0().pr(px(2.)))
                    .when(!left, |panel| panel.left_0().pl(px(2.)))
                    .py(px(8.))
                    .when(left, |panel| panel.pl(px(8.)))
                    .when(!left, |panel| panel.pr(px(8.)))
                    .child(panel),
            )
    }

    fn header(&self, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
        div()
            .h(px(48.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(8.))
            .pl(px(16.))
            .pr(px(8.))
            // The panel's name, what it says of its run, and the room after them take the window
            // by a press, as the title of a window does. Its buttons are not part of that.
            .child(
                drag_handle()
                    .h_full()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(mark(16.))
                    .child(
                        div()
                            .text_size(px(15.))
                            .font_weight(FontWeight::BOLD)
                            .child("Sid"),
                    )
                    .when(self.has_run(), |row| {
                        // The count of the task, as it runs, beside "Working". The other two words
                        // are long, and the count is at the end of the chat besides.
                        let working = match self.count() {
                            Some(count) => format!("{} · {count}", crate::locale::t("Working")),
                            None => crate::locale::t("Working").to_owned(),
                        };
                        let (label, color) = if self.waiting {
                            (
                                crate::locale::t("Needs your input").to_owned(),
                                palette.amber,
                            )
                        } else if let Some(status) = &self.status {
                            (status.clone(), palette.amber)
                        } else {
                            (working, ACCENT)
                        };
                        row.child(
                            div()
                                .px(px(8.))
                                .py(px(2.))
                                .rounded_full()
                                .bg(rgba((color << 8) | 0x18))
                                .text_color(rgb(color))
                                .text_size(px(11.5))
                                .child(label),
                        )
                    }),
            )
            .child(drag_handle().h_full().flex_1())
            // What went wrong is most often looked for while a run is on or just after it
            // failed, so the logs can be taken at any time.
            .child(
                glyph_button("sid-download-logs", "download-circle", palette)
                    .on_click(cx.listener(|browser, _, _, cx| browser.download_agent_logs(cx))),
            )
            .when(!self.has_run(), |row| {
                row.child(
                    glyph_button("sid-history", "history", palette).on_click(cx.listener(
                        |browser, _, _, cx| {
                            let open = !browser.sidebar.history_open;
                            if open {
                                browser.sidebar.refresh_history();
                            }
                            browser.sidebar.history_open = open;
                            cx.notify();
                        },
                    )),
                )
                .child(
                    glyph_button("sid-new-chat", "compose", palette).on_click(cx.listener(
                        |browser, _, window, cx| {
                            browser.sidebar.new_chat();
                            browser
                                .sidebar
                                .input
                                .update(cx, |input, cx| input.set_text("", cx));
                            window.focus(&browser.sidebar.input.read(cx).focus_handle(cx));
                            cx.notify();
                        },
                    )),
                )
            })
            // The panel as big as the window: the Full Agent, where the runs go on as they are.
            .child(glyph_button("sid-full-agent", "expand", palette).on_click(
                cx.listener(|browser, _, window, cx| browser.show_full_agent(window, cx)),
            ))
            .child(
                glyph_button("sid-hide", "close", palette).on_click(
                    cx.listener(|browser, _, window, cx| browser.toggle_agent(window, cx)),
                ),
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
            .gap(px(10.))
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
        if self.transcript.is_empty() {
            return flow.pt(px(26.))
                .child(div().text_center().text_size(px(18.)).font_weight(FontWeight::BOLD)
                    .child(crate::locale::t("What should I do in this tab?")))
                .child(div().text_center().text_color(rgb(palette.muted))
                    .child(crate::locale::t("Watch Sid work on the page and stop it anytime.")))
                .children([
                    ("star", crate::locale::t("Find the best-reviewed option on this page and explain why.")),
                    ("compose", crate::locale::t("Fill in this form with placeholder details and stop before submitting.")),
                    ("document", crate::locale::t("Summarize the key facts on this page.")),
                ].into_iter().enumerate().map(|(index, (glyph, goal))|
                    palette.card().id(("sid-suggestion", index)).p(px(10.)).flex().items_center()
                        .gap(px(10.)).cursor_pointer().hover(|style| style.bg(rgb(palette.wash)))
                        .child(div().flex_none().child(icon(glyph, 16., ACCENT)))
                        .child(goal)
                        .on_click(cx.listener(move |browser, _, window, cx| {
                            browser.sidebar.input.update(cx, |input, cx| input.set_text(goal, cx));
                            window.focus(&browser.sidebar.input.read(cx).focus_handle(cx));
                        }))
                ))
                // The browsing history is asked with `@history`, as the History page asks it.
                .when(!browser.kind.is_private(), |flow| flow.child(
                    palette.card().id("sid-suggestion-history").p(px(10.)).flex().items_center()
                        .gap(px(10.)).cursor_pointer().hover(|style| style.bg(rgb(palette.wash)))
                        .child(div().flex_none().child(icon("history", 16., ACCENT)))
                        .child(crate::locale::t("Find a page you visited before: start with @history"))
                        .on_click(cx.listener(|browser, _, window, cx| {
                            browser.sidebar.input.update(cx, |input, cx| input.set_text("@history ", cx));
                            window.focus(&browser.sidebar.input.read(cx).focus_handle(cx));
                        }))
                ));
        }

        let mut flow = flow.children(self.transcript.iter().enumerate().map(|(index, entry)| {
            let text = div().text_size(px(13.5)).line_height(px(20.));
            match entry {
                Entry::User(message) => div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        text.ml(px(26.))
                            .p(px(10.))
                            .rounded(px(13.))
                            .bg(rgb(palette.wash))
                            .child(self.words.text(message.clone())),
                    )
                    .child(div().flex().justify_end().child(copy_button(
                        index,
                        self.copied(index),
                        palette,
                        cx,
                    ))),
                Entry::Reply(message) => div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(self.words.answer(message, palette, Words::opener(cx)))
                    .child(
                        div()
                            .flex()
                            .child(copy_button(index, self.copied(index), palette, cx)),
                    ),
                Entry::Took { millis, how } => {
                    took_row(palette, std::time::Duration::from_millis(*millis), *how)
                }
                Entry::Sources(sources) => div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .text_size(px(12.))
                    .text_color(rgb(palette.muted))
                    .child(crate::locale::t("Sources"))
                    .children(sources.iter().enumerate().map(|(index, (label, address))| {
                        let address = address.clone();
                        div()
                            .id(("answer-source", index))
                            .text_color(rgb(crate::lively::ACCENT))
                            .cursor_pointer()
                            .truncate()
                            .child(format!("{}. {label}", index + 1))
                            .on_click(cx.listener(move |view, _, window, cx| {
                                view.open_url(address.clone(), true, window, cx)
                            }))
                    })),
                Entry::Picture(picture) => {
                    let address = url::Url::from_file_path(&picture.path).ok();
                    div().child(
                        div()
                            .id(gpui::SharedString::from(picture.path.display().to_string()))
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
                Entry::Note { text, detail } => div()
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
                                .children(
                                    detail
                                        .lines()
                                        .map(|line| div().child(self.words.text(line.to_owned()))),
                                ),
                        )
                    }),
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
            let mut card = palette
                .card()
                .px(px(10.))
                .py(px(8.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(question.text.clone());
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
                card = card.child(div().flex().gap(px(6.)).children(controls.into_iter().map(
                    |(key, answer, allow)| {
                        let id = id.clone();
                        let text = answer.clone();
                        text_button(key, answer, palette).on_click(cx.listener(
                            move |browser, _, _, cx| {
                                browser.answer_agent(&id, text.clone(), allow, cx);
                            },
                        ))
                    },
                )));
            } else {
                // The card both views draw: the run's answers, the one it recommends first, and the person's own words.
                let typing = self.answering.as_deref() == Some(id.as_str());
                flow = flow.child(
                    palette
                        .card()
                        .px(px(10.))
                        .py(px(8.))
                        .child(choice::card(question, typing, palette, cx)),
                );
                continue;
            }
            flow = flow.child(card);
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
