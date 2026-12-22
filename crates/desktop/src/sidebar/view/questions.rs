//! The open questions of a run, which stand after the record until they are answered: those that ask leave, and those
//! that offer answers. A question for a detail is a card of the record (`ask.rs`).

use gpui::{Context, Div, div, prelude::*, px};

use super::{
    super::{Sidebar, ask, sent},
    choice,
};
use crate::{lively::Palette, window::BrowserWindow};

impl Sidebar {
    pub(super) fn open_questions(
        &self,
        mut flow: Div,
        palette: Palette,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        for question in &self.questions {
            let id = &question.id;
            if question.needs_decision() {
                let controls = sent::permission_answers(question.tool);
                flow = flow.child(
                    ask::card(palette, true)
                        .child(ask::kind("shield", crate::locale::t("Permission"), palette))
                        .child(ask::question(question.text.clone(), palette.ink))
                        .child(div().flex().flex_wrap().gap(px(8.)).children(controls.map(
                            |(answer, allow)| {
                                let id = id.clone();
                                let key = format!("{id}-{}", if allow { "yes" } else { "no" });
                                ask::pill(
                                    gpui::SharedString::from(key),
                                    answer,
                                    allow,
                                    36.,
                                    None,
                                    true,
                                    palette,
                                )
                                .on_click(cx.listener(
                                    move |browser, _, _, cx| {
                                        browser.answer_agent(
                                            &id,
                                            answer.to_owned(),
                                            Some(allow),
                                            cx,
                                        );
                                    },
                                ))
                            },
                        ))),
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
        flow
    }
}
