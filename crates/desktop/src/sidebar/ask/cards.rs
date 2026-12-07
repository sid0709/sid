use gpui::{Context, Div, ElementId, FontWeight, SharedString, Stateful, div, prelude::*, px, rgb};

use crate::{
    address_bar::Submit,
    icons::icon,
    lively::{ACCENT, Palette},
    locale::{phrase, t},
    window::BrowserWindow,
};

use super::super::composer::tip;
use super::{Ask, Fact, Keeping, Offer, State};

const KEEP_PRIVATE_HELP: &str =
    "Kept in your vault as a private detail: the agent types it without ever reading it.";
/// The narrowest a button of the page's answers is, and the space between two.
const OPTION_WIDTH: f32 = 96.;
const OPTION_GAP: f32 = 6.;

/// A card of the chat: raised while it waits for the person, flat once it asks nothing.
fn card(palette: Palette, decides: bool) -> Div {
    // The surface's line takes the 14th point of the padding.
    let card = palette.card().p(px(13.)).flex().flex_col();
    if decides {
        card.shadow(palette.raised_lift())
    } else {
        card
    }
}

/// The system font's medium weighs 530, and a request for 500 falls back to regular.
const MEDIUM: FontWeight = FontWeight(530.);

/// What a card says, with 3 points between its lines and none above the first or under the last.
fn prose(text: impl Into<SharedString>, color: u32) -> Div {
    words(text, 14., 20., color).my(px(-1.5))
}

/// Words of a card, in a size and its line.
fn words(text: impl Into<SharedString>, size: f32, line: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(line))
        .text_color(rgb(color))
        .child(text.into())
}

/// The pill: Sid's blue on its shadow for the one button to press (`primary`), else white with the
/// control line. A blue one that cannot be pressed yet is flat grey.
fn pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    height: f32,
    room: Option<f32>,
    enabled: bool,
    palette: Palette,
) -> Stateful<Div> {
    // An answer gets `room` for its words and ends a long one with "…". Clamped to a line rather
    // than kept from wrapping: GPUI measures words that never wrap once, before it knows the room.
    let words = div().child(label.into());
    let words = match room {
        Some(room) => words
            .w(px(room))
            .line_clamp(1)
            .text_ellipsis()
            .text_center(),
        None => words.whitespace_nowrap(),
    };
    let pill = div()
        .id(id)
        .h(px(height))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .px(px(14.))
        .rounded_full()
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(words);
    if primary && enabled {
        pill.bg(rgb(ACCENT))
            .text_color(rgb(0xffffff))
            .shadow(palette.button_lift(ACCENT, 0.30))
            .cursor_pointer()
            .active(|style| style.opacity(0.85))
    } else if primary {
        pill.bg(rgb(palette.hover()))
            .text_color(rgb(palette.tertiary()))
    } else {
        // The line takes a point of the padding.
        let pill = pill
            .px(px(13.))
            .bg(rgb(palette.surface))
            .border_1()
            .border_color(rgb(palette.outline))
            .text_color(rgb(palette.ink));
        if enabled {
            let edge = palette.faded(palette.tertiary(), 0.6);
            pill.cursor_pointer()
                .hover(move |style| style.bg(rgb(palette.wash)).border_color(edge))
                .active(|style| style.bg(rgb(palette.wash)))
        } else {
            pill.opacity(0.45)
        }
    }
}

/// The quiet link: small, grey and underlined.
fn link(id: impl Into<ElementId>, label: &'static str, palette: Palette) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .text_size(px(12.5))
        .line_height(px(16.))
        .font_weight(MEDIUM)
        .text_color(rgb(palette.muted))
        .underline()
        .cursor_pointer()
        .active(|style| style.opacity(0.6))
        .child(label)
}

/// An icon in the room its symbol takes: drawn `size` square, `left` of the room's edge when its
/// own margin is wider than the symbol's, and centred over the room's height.
fn mark(name: &'static str, (width, height): (f32, f32), size: f32, left: f32, color: u32) -> Div {
    div()
        .w(px(width))
        .h(px(height))
        .flex_none()
        .flex()
        .items_center()
        .child(icon(name, size, color).ml(px(left)))
}

/// What the vault says of a kept answer, which names its title. The vault writes it in English:
/// the sentences it writes are told again in the language of the screens.
fn kept_words(said: &str) -> String {
    let titled = |head: &str| {
        said.strip_prefix(head)
            .and_then(|rest| rest.strip_suffix('.'))
    };
    if let Some(title) = titled("Kept privately in your vault as ") {
        phrase("Kept privately in your vault as {}.", &[&title])
    } else if let Some(title) = titled("Kept in your vault as ") {
        phrase("Kept in your vault as {}.", &[&title])
    } else if said == "Sent to the run. It could not be kept in your vault." {
        t("Sent to the run. It could not be kept in your vault.").to_owned()
    } else {
        said.to_owned()
    }
}

/// What the vault says of a Yes or No it kept as an answer, which names its question.
fn saved_words(saved: &str) -> String {
    let answer = saved
        .strip_prefix("Saved to your answers: ")
        .and_then(|rest| rest.rsplit_once(" — "));
    match answer {
        Some((title, "Yes")) => phrase("Saved to your answers: {} — {}", &[&title, &t("Yes")]),
        Some((title, "No")) => phrase("Saved to your answers: {} — {}", &[&title, &t("No")]),
        _ => saved.to_owned(),
    }
}

/// What the person is told of the answers a run offers to keep.
fn offer_words(count: usize) -> String {
    let answers = if count == 1 {
        t("1 answer").to_owned()
    } else {
        phrase("{} answers", &[&count])
    };
    phrase(
        "I can keep {} from this run for next time. Nothing is saved unless you say so.",
        &[&answers],
    )
}

/// What was kept, behind a mint check.
fn kept(text: impl Into<SharedString>, palette: Palette) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(8.))
        .child(mark(
            "check-circle-fill",
            (14., 14.),
            16.,
            -1.,
            palette.mint(),
        ))
        .child(words(text, 12.5, 14., palette.mint()).flex_1().min_w_0())
}

impl Ask {
    /// The card, `inner` points wide inside. `vault` when the window has one to keep the answer,
    /// and `running` while a run goes on in the chat.
    pub(in crate::sidebar) fn render(
        &self,
        palette: Palette,
        vault: bool,
        running: bool,
        inner: f32,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let open = matches!(self.state, State::Open);
        let about = if self.question.about.is_empty() {
            t("A question for you")
        } else {
            &self.question.about
        };
        let head = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(if self.keep_private {
                mark("lock-fill", (14., 16.), 18., -2.75, palette.accent_ink())
            } else {
                mark(
                    "question-bubble",
                    (18.5, 17.),
                    18.,
                    0.,
                    palette.accent_ink(),
                )
            })
            .child(
                words(about.to_owned(), 13., 16., palette.ink)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .when(self.waited && open, |head| {
                head.child(words(t("The run waits"), 12., 15., palette.muted).flex_none())
            });
        let card = card(palette, open)
            .gap(px(10.))
            .child(head)
            .child(prose(self.question.text.clone(), palette.ink));
        match &self.state {
            State::Open => self.render_open(card, palette, vault, running, inner, cx),
            State::Answered(said) => card.child(kept(kept_words(said), palette)),
            State::Skipped => card.child(words(
                t("Skipped: the field is left for you on the page."),
                12.,
                15.,
                palette.tertiary(),
            )),
        }
    }

    fn render_open(
        &self,
        mut card: Div,
        palette: Palette,
        vault: bool,
        running: bool,
        inner: f32,
        cx: &Context<BrowserWindow>,
    ) -> Div {
        let id = self.card;
        if !self.question.options.is_empty() {
            let columns = ((inner + OPTION_GAP) / (OPTION_WIDTH + OPTION_GAP))
                .floor()
                .max(1.) as u16;
            // A column's width, less the pill's padding.
            let room = (inner - OPTION_GAP * f32::from(columns - 1)) / f32::from(columns) - 28.;
            card = card.child(
                div()
                    .grid()
                    .grid_cols(columns)
                    .gap(px(OPTION_GAP))
                    .children(
                        self.question
                            .options
                            .iter()
                            .enumerate()
                            .map(|(at, option)| {
                                let answer = option.clone();
                                pill(
                                    SharedString::from(format!("sid-ask-{id}-option-{at}")),
                                    option.clone(),
                                    false,
                                    30.,
                                    Some(room),
                                    true,
                                    palette,
                                )
                                .w_full()
                                .min_w_0()
                                .on_click(cx.listener(
                                    move |browser, _, _, cx| {
                                        browser.answer_ask(id, Some(answer.clone()), cx);
                                    },
                                ))
                            }),
                    ),
            );
        }
        let ready = !self.field.read(cx).text().trim().is_empty();
        let field = div()
            .flex_1()
            .min_w_0()
            .h(px(34.))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(px(10.))
            .bg(rgb(palette.surface))
            .border_1()
            .border_color(rgb(palette.outline))
            .text_size(px(13.))
            .line_height(px(16.))
            .on_action(cx.listener(move |browser, _: &Submit, _, cx| {
                browser.answer_ask(id, None, cx);
            }))
            .child(self.field.clone());
        let send = pill(
            ("sid-ask-send", id),
            t("Send"),
            true,
            34.,
            None,
            ready,
            palette,
        )
        .when(ready, |send| {
            send.on_click(cx.listener(move |browser, _, _, cx| browser.answer_ask(id, None, cx)))
        });
        let tick = div()
            .size(px(18.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.));
        let tick = if self.keep_private {
            tick.bg(rgb(ACCENT)).child(icon("tick", 16., 0xffffff))
        } else {
            tick.bg(rgb(palette.surface))
                .border(px(1.5))
                .border_color(rgb(palette.outline))
        };
        let keep = div()
            .id(("sid-ask-keep", id))
            .flex()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .child(tick)
            .child(words(t("Keep private"), 12.5, 16., palette.ink))
            .tooltip(tip(t(KEEP_PRIVATE_HELP), palette))
            .on_click(cx.listener(move |browser, _, _, cx| browser.keep_privately(id, cx)));
        card =
            card.child(div().flex().gap(px(6.)).child(field).child(send))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(keep)
                        .child(div().flex_1())
                        .child(link(("sid-ask-skip", id), t("Skip"), palette).on_click(
                            cx.listener(move |browser, _, _, cx| browser.skip_ask(id, cx)),
                        )),
                );
        if vault {
            let footer = if running {
                t("Your answer is kept in your vault, so you are not asked again.")
            } else {
                t("Your answer is kept in your vault, and the task goes on with it.")
            };
            card = card.child(words(footer, 12., 15., palette.muted));
        }
        if !self.note.is_empty() {
            card = card.child(
                words(t(self.note), 12., 15., palette.amber).font_weight(FontWeight::SEMIBOLD),
            );
        }
        card
    }
}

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

#[cfg(test)]
mod tests {
    use crate::locale::testing::drawn_in;

    use super::*;

    #[test]
    fn the_vaults_sentences_read_as_it_wrote_them_in_english() {
        for count in [1, 2, 7] {
            assert_eq!(offer_words(count), memory_vault::asks::offer(count));
        }
        for said in [
            "Kept in your vault as Phone.",
            "Kept privately in your vault as Phone.",
            "Sent to the run. It could not be kept in your vault.",
            "A sentence the vault may write later.",
        ] {
            assert_eq!(kept_words(said), said);
        }
        for saved in [
            "Saved to your answers: Are you over 18? — Yes",
            "Saved to your answers: Are you over 18? — No",
            "A sentence the vault may write later.",
        ] {
            assert_eq!(saved_words(saved), saved);
        }
    }

    #[test]
    fn the_vaults_sentences_are_told_in_korean_with_their_titles() {
        let (said, missing) = drawn_in(true, || {
            [
                offer_words(1),
                offer_words(3),
                kept_words("Kept in your vault as Phone."),
                kept_words("Kept privately in your vault as Phone."),
                kept_words("Sent to the run. It could not be kept in your vault."),
                saved_words("Saved to your answers: Are you over 18? — Yes"),
            ]
        });
        assert!(missing.is_empty(), "no Korean for {missing:?}");
        assert!(said[0].contains("답변 1개") && said[1].contains("답변 3개"));
        assert!(said[2].contains("‘Phone’") && said[3].contains("‘Phone’"));
        assert!(said[5].contains("Are you over 18?") && said[5].ends_with("예"));
        assert!(said.iter().all(|line| !line.contains("{}")));
    }
}
