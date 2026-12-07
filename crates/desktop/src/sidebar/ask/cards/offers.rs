//! The cards of the answers a run offers to keep, and of the yes or no it stopped on.

use super::*;

impl Offer {
    pub(in crate::sidebar) fn render(&self, palette: Palette, cx: &Context<BrowserWindow>) -> Div {
        let id = self.card;
        let open = self
            .answers
            .iter()
            .any(|(_, keeping)| *keeping == Keeping::Open);
        let rows = self
            .answers
            .iter()
            .enumerate()
            .map(|(at, (proposal, keeping))| {
                let row = div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .when(!proposal.title.is_empty(), |row| {
                        row.child(
                            words(proposal.title.clone(), 13., 16., palette.ink)
                                .font_weight(MEDIUM),
                        )
                    })
                    .child(words(proposal.text.clone(), 11., 14., palette.muted).line_clamp(5));
                match keeping {
                    Keeping::Open => row.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(
                                pill(
                                    SharedString::from(format!("sid-offer-{id}-save-{at}")),
                                    t("Save"),
                                    true,
                                    30.,
                                    None,
                                    true,
                                    palette,
                                )
                                .on_click(cx.listener(
                                    move |browser, _, _, cx| {
                                        browser.answer_proposal(id, at, true, cx);
                                    },
                                )),
                            )
                            .child(
                                link(
                                    SharedString::from(format!("sid-offer-{id}-skip-{at}")),
                                    t("Skip"),
                                    palette,
                                )
                                .on_click(cx.listener(
                                    move |browser, _, _, cx| {
                                        browser.answer_proposal(id, at, false, cx);
                                    },
                                )),
                            ),
                    ),
                    Keeping::Saved => row.child(kept(t("Saved to your answers"), palette)),
                    Keeping::Skipped => {
                        row.child(words(t("Skipped"), 11., 14., palette.tertiary()))
                    }
                }
            });
        card(palette, open)
            .gap(px(8.))
            .child(prose(offer_words(self.answers.len()), palette.ink))
            .child(div().flex().flex_col().gap(px(10.)).children(rows))
    }
}

impl Fact {
    /// `vault` when the window has one to keep the answer, and `working` while a run does, when
    /// the buttons wait.
    pub(in crate::sidebar) fn render(
        &self,
        palette: Palette,
        vault: bool,
        working: bool,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let id = self.card;
        let mut card = card(palette, !self.pressed)
            .gap(px(8.))
            .child(prose(self.question.clone(), palette.ink));
        if self.pressed {
            return card.when(!self.saved.is_empty(), |card| {
                card.child(words(saved_words(&self.saved), 12., 15., palette.muted))
            });
        }
        let answers = [(true, "Yes"), (false, "No")].map(|(yes, label)| {
            pill(
                SharedString::from(format!("sid-fact-{id}-{label}")),
                t(label),
                false,
                36.,
                None,
                !working,
                palette,
            )
            .flex_1()
            .when(!working, |button| {
                button.on_click(
                    cx.listener(move |browser, _, _, cx| browser.answer_fact(id, yes, cx)),
                )
            })
        });
        card = card.child(div().flex().gap(px(8.)).children(answers));
        if vault {
            card = card.child(words(
                t("Your answer is kept in your answers for next time."),
                12.,
                15.,
                palette.muted,
            ));
        }
        card
    }
}
