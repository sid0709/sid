use gpui::{
    Context, Div, Focusable as _, FontWeight, IntoElement, MouseButton, Window, div, prelude::*,
    px, rgb, rgba,
};

use crate::{
    chrome::drag_handle,
    icons::{icon, mark},
    lively::{ACCENT, DARK, LIGHT, Palette},
    window::BrowserWindow,
};

use super::{
    Command, Entry, Sidebar,
    key_card::key_card,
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
                        let (label, color) = if self.waiting {
                            (crate::locale::t("Needs your input"), palette.amber)
                        } else {
                            (crate::locale::t("Working"), ACCENT)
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
            .when(!self.has_run(), |row| {
                row.child(
                    text_button(
                        "sid-agent-settings".into(),
                        crate::locale::t("Settings").into(),
                        palette,
                    )
                    .on_click(
                        cx.listener(|browser, _, window, cx| {
                            browser.open_agent_settings(window, cx)
                        }),
                    ),
                )
                .child(
                    glyph_button("sid-history", "history", palette).on_click(cx.listener(
                        |browser, _, _, cx| {
                            browser.sidebar.history_open = !browser.sidebar.history_open;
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
            }));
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
                ));
        }

        let mut flow = flow.children(self.transcript.iter().enumerate().map(|(index, entry)| {
            let text = div().text_size(px(13.5)).line_height(px(20.));
            match entry {
                Entry::User(message) => text
                    .ml(px(26.))
                    .p(px(10.))
                    .rounded(px(13.))
                    .bg(rgb(palette.wash))
                    .child(self.words.text(message.clone())),
                Entry::Reply(message) => {
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .children(message.lines().map(|line| {
                            div()
                                .min_h(px(6.))
                                .text_size(px(13.5))
                                .line_height(px(20.))
                                .child(self.words.text(line.to_owned()))
                        }))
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
                Entry::Activity(message) => activity(palette, message),
                Entry::Note { text, detail } => div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(activity(palette, text))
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
                Entry::Draft(draft) => draft.card(index, palette, !self.has_run(), cx),
                Entry::NeedsKey { task } => {
                    key_card(index, task, self.has_key, self.has_run(), palette, cx)
                }
                Entry::Ask(ask) => ask.render(palette, vault, self.run.is_some(), inner, cx),
                Entry::Offer(offer) => offer.render(palette, cx),
                Entry::Fact(fact) => fact.render(palette, vault, self.working(), cx),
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
                card = card.children(question.options.iter().enumerate().map(|(index, option)| {
                    let id = id.clone();
                    let text = option.clone();
                    text_button(format!("{id}-{index}"), option.clone(), palette).on_click(
                        cx.listener(move |browser, _, _, cx| {
                            browser.answer_agent(&id, text.clone(), None, cx);
                        }),
                    )
                }));
            }
            flow = flow.child(card);
        }
        if self.waiting && !self.awaiting && self.questions.is_empty() {
            flow = flow.child(
                text_button(
                    "sid-resume".into(),
                    crate::locale::t("Continue").into(),
                    palette,
                )
                .on_click(cx.listener(|browser, _, _, cx| {
                    browser.send_agent_command(Command::Continue, cx);
                })),
            );
        }
        flow
    }

    fn history_menu(&self, palette: Palette, cx: &Context<BrowserWindow>) -> impl IntoElement {
        palette
            .card()
            .id("sid-chat-history")
            .absolute()
            .right(px(9.))
            .top(px(45.))
            .w(px(236.))
            .max_h(px(290.))
            .overflow_y_scroll()
            .p(px(6.))
            .shadow(palette.panel_lift())
            .when(self.history.is_empty(), |menu| {
                menu.child(div().p(px(7.)).child(crate::locale::t("No previous chats")))
            })
            .children(
                self.history
                    .iter()
                    .enumerate()
                    .rev()
                    .filter_map(|(index, (entries, _))| {
                        let Entry::User(goal) = entries.first()? else {
                            return None;
                        };
                        Some(
                            div()
                                .id(("sid-old-chat", index))
                                .truncate()
                                .px(px(8.))
                                .py(px(7.))
                                .rounded(px(7.))
                                .cursor_pointer()
                                .hover(|style| style.bg(rgb(palette.wash)))
                                .child(super::first_line(goal))
                                .on_click(cx.listener(move |browser, _, _, cx| {
                                    browser.sidebar.restore_chat(index);
                                    cx.notify();
                                })),
                        )
                    }),
            )
    }
}

/// A line of what a run is doing, behind a dot.
fn activity(palette: Palette, message: &str) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .text_color(rgb(palette.muted))
        .child(
            div()
                .flex_none()
                .pt(px(5.))
                .child(div().size(px(6.)).rounded_full().bg(rgb(ACCENT))),
        )
        .child(
            div()
                .min_w_0()
                .line_height(px(17.))
                .child(gpui::SharedString::from(message.to_owned())),
        )
}

fn glyph_button(id: &'static str, glyph: &'static str, palette: Palette) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .size(px(30.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover(|style| style.bg(rgb(palette.wash)))
        .child(icon(glyph, 15., palette.muted))
}

pub(super) fn text_button(id: String, text: String, palette: Palette) -> gpui::Stateful<Div> {
    div()
        .id(gpui::SharedString::from(id))
        .px(px(10.))
        .py(px(5.))
        .rounded(px(7.))
        .bg(rgb(palette.canvas))
        .cursor_pointer()
        .hover(|style| style.bg(rgb(palette.wash)))
        .child(text)
}
