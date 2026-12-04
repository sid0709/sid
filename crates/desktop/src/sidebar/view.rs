use gpui::{Context, Div, Focusable as _, FontWeight, IntoElement, div, prelude::*, px, rgb, rgba};

use crate::{
    icons::{icon, mark},
    lively::{ACCENT, DARK, LIGHT, Palette},
    window::BrowserWindow,
};

use super::{Command, Entry, Sidebar};

impl Sidebar {
    pub(crate) fn render(
        &self,
        width: f32,
        expanded: f32,
        left: bool,
        light: bool,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let palette = if light { LIGHT } else { DARK };
        let mut panel = palette
            .card()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .text_color(rgb(palette.ink))
            .shadow(palette.panel_lift())
            .child(self.header(palette, cx))
            .child(
                div()
                    .id("sid-flow")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .px(px(16.))
                    .py(px(10.))
                    .child(self.content(palette, cx)),
            )
            .child(self.composer(palette, cx));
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
            .child(mark(16.))
            .child(
                div()
                    .text_size(px(15.))
                    .font_weight(FontWeight::BOLD)
                    .child("Sid"),
            )
            .when(self.has_run(), |row| {
                let (label, color) = if self.waiting {
                    ("Needs your input", palette.amber)
                } else {
                    ("Working", ACCENT)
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
            })
            .child(div().flex_1())
            .when(!self.has_run(), |row| {
                row.child(
                    text_button("sid-agent-settings".into(), "Settings".into(), palette).on_click(
                        cx.listener(|browser, _, _, cx| browser.reveal_agent_settings(cx)),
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

    fn content(&self, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
        let flow = div().flex().flex_col().gap(px(10.));
        if self.transcript.is_empty() {
            return flow.pt(px(26.))
                .child(div().text_center().text_size(px(18.)).font_weight(FontWeight::BOLD)
                    .child("What should I do in this tab?"))
                .child(div().text_center().text_color(rgb(palette.muted))
                    .child("Watch Sid work on the page and stop it anytime."))
                .children([
                    ("star", "Find the best-reviewed option on this page and explain why."),
                    ("compose", "Fill in this form with placeholder details and stop before submitting."),
                    ("document", "Summarize the key facts on this page."),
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

        let mut flow = flow.children(self.transcript.iter().map(|entry| {
            let text = div().text_size(px(13.5)).line_height(px(20.));
            match entry {
                Entry::User(message) => text
                    .ml(px(26.))
                    .p(px(10.))
                    .rounded(px(13.))
                    .bg(rgb(palette.wash))
                    .child(message.clone()),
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
                                .child(gpui::SharedString::from(line.to_owned()))
                        }))
                }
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
                Entry::Activity(message) => div()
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
                    .child(div().min_w_0().line_height(px(17.)).child(message.clone())),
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
                            "Allow this call"
                        } else {
                            "Allow for this task"
                        }
                        .to_owned(),
                        Some(true),
                    ),
                    (format!("{id}-no"), "Don’t allow".to_owned(), Some(false)),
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
            } else if !question.private {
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
        if self.waiting
            && self
                .questions
                .iter()
                .all(|question| question.private && question.vault.is_none())
        {
            flow = flow.child(
                text_button("sid-resume".into(), "Continue".into(), palette).on_click(cx.listener(
                    |browser, _, _, cx| {
                        browser.send_agent_command(Command::Continue, cx);
                    },
                )),
            );
        }
        flow
    }

    fn composer(&self, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
        let has_text = self.selection.is_none() && !self.input.read(cx).text().trim().is_empty();
        div()
            .m(px(10.))
            .px(px(9.))
            .py(px(5.))
            .rounded(px(14.))
            .border_1()
            .border_color(rgb(palette.outline))
            .bg(rgb(palette.plate))
            .flex()
            .items_center()
            .gap(px(5.))
            .child(self.input.clone())
            .when(self.has_run(), |row| {
                row.child(
                    glyph_button("sid-stop", "stop", palette).on_click(
                        cx.listener(|browser, _, _, cx| browser.stop_agent("Stopped.", cx)),
                    ),
                )
            })
            .child(
                div()
                    .id("sid-send")
                    .size(px(30.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(9.))
                    .bg(rgb(ACCENT))
                    .opacity(if has_text { 1. } else { 0.48 })
                    .when(has_text, |button| {
                        button
                            .cursor_pointer()
                            .hover(|style| style.bg(rgb(0x2e57db)))
                            .on_click(cx.listener(|browser, _, window, cx| {
                                browser.submit_agent(window, cx)
                            }))
                    })
                    .child(icon("send", 16., 0xffffff)),
            )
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
                menu.child(div().p(px(7.)).child("No previous chats"))
            })
            .children(
                self.history
                    .iter()
                    .enumerate()
                    .rev()
                    .filter_map(|(index, entries)| {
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
                                .child(goal.clone())
                                .on_click(cx.listener(move |browser, _, _, cx| {
                                    browser.sidebar.restore_chat(index);
                                    cx.notify();
                                })),
                        )
                    }),
            )
    }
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

fn text_button(id: String, text: String, palette: Palette) -> gpui::Stateful<Div> {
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
