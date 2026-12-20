//! What Sid asks in the conversation, each as a card (docs/full-agent-harness.md §3.5, §12.4): a question with its
//! answers (the card the panel draws too, `cards::choice_card`), leave for something, a detail of the person's with a
//! field of its own, a value to enter on the page, an answer offered to keep, a yes-or-no. Each answer goes back as
//! the harness's intent for that question, and the harness decides what it means; an answered question is one line.

use crate::named::Named as _;
use design_tokens::radius;
use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px,
};
use sid_harness::mission::{Ask, AskAnswer, AskKind, AskState, Fact, Intent, Offer, OfferState};

use super::{
    chat::{bubble, sid_row},
    parts::button,
};
use crate::{
    AgentHome,
    assets::sf_icon_w,
    cards::{CardChoice, CardColors, ChoiceCard, choice_card},
    home::Shown,
    theme::SfTheme,
};

/// The card of an open question: warm, with a line a little stronger than a card's, since it is what waits on the
/// person.
fn open_card(theme: SfTheme) -> Div {
    let t = theme.t;
    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(13.))
        .rounded(radius::CARD)
        .bg(t.panel)
        .border_1()
        .border_color(t.hairline_strong)
}

fn question_words(ask: &Ask, theme: SfTheme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(
            div()
                .text_size(px(16.))
                .line_height(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(ask.question.text.clone())),
        )
        .when(!ask.question.why.is_empty(), |words| {
            words.child(
                div()
                    .text_size(px(13.))
                    .line_height(px(19.))
                    .text_color(theme.ink2)
                    .child(SharedString::from(ask.question.why.clone())),
            )
        })
}

/// A question as the conversation shows it now: its card while it is open, Sid's words once it is answered or
/// skipped (the person's answer is their own line, after it), nothing once it closed with its run.
pub(super) fn ask(
    home: &AgentHome,
    mission: &Shown,
    ask: &Ask,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Option<AnyElement> {
    let skipped = match &ask.state {
        AskState::Open => return Some(open(home, mission.key, ask, theme, window, cx)),
        AskState::Answered { .. } => false,
        AskState::Skipped => true,
        AskState::Closed => return None,
    };
    Some(
        sid_row(
            theme,
            bubble(theme)
                .child(SharedString::from(ask.question.text.clone()))
                .when(skipped, |bubble| {
                    bubble.child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(theme.ink3)
                            .child("Skipped"),
                    )
                }),
        )
        .into_any_element(),
    )
}

fn open(
    home: &AgentHome,
    key: u64,
    ask: &Ask,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> AnyElement {
    let id = ask.id.clone();
    let card = match &ask.kind {
        AskKind::Reply if !ask.question.options.is_empty() => {
            let choices: Vec<CardChoice> = ask
                .question
                .options
                .iter()
                .map(|option| CardChoice {
                    label: option.label.clone().into(),
                    detail: option.detail.clone().into(),
                    recommended: option.recommended,
                })
                .collect();
            let colors = CardColors {
                ink: theme.ink,
                muted: theme.ink2,
                accent: theme.ink,
                accent_soft: theme.card,
                line: theme.t.hairline_card,
                hover: theme.t.hover_ghost,
                surface: theme.card,
            };
            let content = choice_card(
                ChoiceCard {
                    key: &format!("fa-ask-{key}-{}-{}", id.leg, id.id),
                    question: &ask.question.text,
                    why: &ask.question.why,
                    choices: &choices,
                    open: true,
                    answered: None,
                    recommended: "Recommended",
                    other: "Or type your own answer below",
                    typing: home.answers_in_own_words(key, &id),
                },
                colors,
                cx,
                {
                    let id = id.clone();
                    move |home: &mut AgentHome, label, _, cx| {
                        home.answer(key, id.clone(), AskAnswer::Text { text: label }, cx);
                    }
                },
                move |home: &mut AgentHome, window, cx| {
                    home.answer_in_own_words(key, id.clone(), window, cx);
                },
            );
            open_card(theme).child(content)
        }
        AskKind::Reply => {
            let typing = home.answers_in_own_words(key, &id);
            open_card(theme).child(question_words(ask, theme)).child(
                div()
                    .id(SharedString::from(format!(
                        "fa-own-{key}-{}-{}",
                        id.leg, id.id
                    )))
                    .text_size(px(13.))
                    .text_color(if typing { theme.ink } else { theme.ink3 })
                    .cursor_pointer()
                    .child("Type your answer below.")
                    .on_click(cx.listener(move |home, _, window, cx| {
                        home.answer_in_own_words(key, id.clone(), window, cx);
                    })),
            )
        }
        AskKind::Permission | AskKind::ToolPermission => {
            let allow = if ask.kind == AskKind::ToolPermission {
                "Allow this call"
            } else {
                "Allow for this task"
            };
            let (yes, no) = (id.clone(), id);
            open_card(theme).child(question_words(ask, theme)).child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(8.))
                    .child(button(
                        SharedString::from(format!("fa-allow-{key}-{}", yes.id)),
                        allow,
                        true,
                        theme,
                        cx.listener(move |home, _, _, cx| {
                            let answer = AskAnswer::Decision {
                                allow: true,
                                said: allow.into(),
                            };
                            home.answer(key, yes.clone(), answer, cx);
                        }),
                    ))
                    .child(button(
                        SharedString::from(format!("fa-deny-{key}-{}", no.id)),
                        "Don’t allow",
                        false,
                        theme,
                        cx.listener(move |home, _, _, cx| {
                            let answer = AskAnswer::Decision {
                                allow: false,
                                said: "Don’t allow".into(),
                            };
                            home.answer(key, no.clone(), answer, cx);
                        }),
                    )),
            )
        }
        AskKind::Detail { .. } => detail(home, key, ask, theme, window, cx),
        AskKind::Private => open_card(theme)
            .child(question_words(ask, theme))
            .child(div().text_size(px(13.)).text_color(theme.ink2).child(
                "This stays between you and the page: enter it there yourself, then continue.",
            ))
            .child(on_the_page(key, "ask", theme, cx)),
    };
    card.into_any_element()
}

/// The buttons for what the person does on the page themselves: go to the tab, and say when they are done. `of`
/// tells the buttons of a question's card from those of the card of a run that stopped.
fn on_the_page(key: u64, of: &str, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    div()
        .flex()
        .flex_wrap()
        .gap(px(8.))
        .child(button(
            SharedString::from(format!("fa-continue-{of}-{key}")),
            "Continue",
            true,
            theme,
            cx.listener(move |home, _, _, cx| home.intend(key, Intent::Continue, cx)),
        ))
        .child(button(
            SharedString::from(format!("fa-page-{of}-{key}")),
            "Open tab",
            false,
            theme,
            cx.listener(move |home, _, _, cx| home.open_tab(key, cx)),
        ))
}

/// A question for a detail of the person's: the first one open has the field, where Enter answers; the vault keeps
/// the answer, privately when the person says so.
fn detail(
    home: &AgentHome,
    key: u64,
    ask: &Ask,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Div {
    let card = open_card(theme).child(question_words(ask, theme));
    let first = home
        .shown()
        .and_then(|mission| mission.detail_ask())
        .is_some_and(|first| first.id == ask.id);
    if !first {
        return card.child(
            div()
                .text_size(px(13.))
                .text_color(theme.ink3)
                .child("Answer the question above first."),
        );
    }
    let focused = {
        use gpui::Focusable as _;
        home.detail.read(cx).focus_handle(cx).is_focused(window)
    };
    let skip = ask.id.clone();
    card.child(
        div()
            .h(px(42.))
            .px(px(14.))
            .flex()
            .items_center()
            .rounded(radius::FIELD)
            .bg(theme.card)
            .border_1()
            .border_color(if focused {
                theme.t.ink
            } else {
                theme.t.hairline_control
            })
            .text_size(px(15.))
            .child(home.detail.clone()),
    )
    .child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(button(
                SharedString::from(format!("fa-detail-{key}")),
                "Answer",
                true,
                theme,
                cx.listener(|home, _, _, cx| home.answer_detail(cx)),
            ))
            .child(button(
                SharedString::from(format!("fa-skip-{key}")),
                "Skip",
                false,
                theme,
                cx.listener(move |home, _, _, cx| home.skip(key, skip.clone(), cx)),
            ))
            .child(div().flex_1())
            .child(
                div()
                    .id(("fa-private", key))
                    .named(move || format!("fa-private-{key}"))
                    .flex()
                    .items_center()
                    .gap(px(7.))
                    .cursor_pointer()
                    .text_size(px(13.))
                    .text_color(theme.ink2)
                    .child(
                        div()
                            .size(px(16.))
                            .rounded(px(5.))
                            .border(px(1.5))
                            .border_color(if home.private {
                                theme.t.primary
                            } else {
                                theme.hair2
                            })
                            .bg(if home.private {
                                theme.t.primary
                            } else {
                                theme.card
                            })
                            .flex()
                            .items_center()
                            .justify_center()
                            .when(home.private, |tick| {
                                tick.child(sf_icon_w("check", 12., "2.8", theme.t.on_primary))
                            }),
                    )
                    .child("Keep it private")
                    .on_click(cx.listener(|home, _, _, cx| home.toggle_private(cx))),
            ),
    )
}

/// The run stopped for the person to act on the page.
pub(super) fn handoff(key: u64, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    open_card(theme)
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(19.))
                .text_color(theme.ink2)
                .child("When you are done on the page, Sid goes on from where it is."),
        )
        .child(on_the_page(key, "handoff", theme, cx))
}

/// An answer the run typed that the vault does not have: kept only if the person says so.
pub(super) fn offer(
    key: u64,
    offer: &Offer,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Option<AnyElement> {
    let title = SharedString::from(offer.proposal.title.clone());
    let row = match offer.state {
        OfferState::Declined => return None,
        OfferState::Kept => bubble(theme).child(
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .text_size(px(13.))
                .text_color(theme.ink2)
                .child(sf_icon_w("check", 15., "2.4", theme.ok))
                .child("Kept in your vault:")
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child(title),
                ),
        ),
        OfferState::Open => {
            let (keep, pass) = (offer.id.clone(), offer.id.clone());
            open_card(theme)
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink2)
                        .child("Keep this for next time?"),
                )
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(theme.ink2)
                        .line_clamp(4)
                        .child(SharedString::from(offer.proposal.text.clone())),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(button(
                            SharedString::from(format!("fa-keep-{key}-{}", keep.id)),
                            "Keep",
                            true,
                            theme,
                            cx.listener(move |home, _, _, cx| {
                                home.keep(key, keep.clone(), true, cx)
                            }),
                        ))
                        .child(button(
                            SharedString::from(format!("fa-pass-{key}-{}", pass.id)),
                            "Not now",
                            false,
                            theme,
                            cx.listener(move |home, _, _, cx| {
                                home.keep(key, pass.clone(), false, cx)
                            }),
                        )),
                )
        }
    };
    Some(if offer.state == OfferState::Open {
        row.into_any_element()
    } else {
        sid_row(theme, row).into_any_element()
    })
}

/// A yes-or-no about the person that a run stopped on: its card until it is answered, then Sid's words with what
/// the vault kept of the answer (the answer itself is the person's line, after it).
pub(super) fn fact(key: u64, fact: &Fact, theme: SfTheme, cx: &Context<AgentHome>) -> AnyElement {
    let question = SharedString::from(fact.question.clone());
    if fact.answered.is_none() {
        let (yes, no) = (fact.question.clone(), fact.question.clone());
        return open_card(theme)
            .child(
                div()
                    .text_size(px(16.))
                    .line_height(px(22.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(question),
            )
            .child(
                div()
                    .flex()
                    .gap(px(8.))
                    .child(button(
                        SharedString::from(format!("fa-yes-{key}")),
                        "Yes",
                        true,
                        theme,
                        cx.listener(move |home, _, _, cx| home.fact(key, yes.clone(), true, cx)),
                    ))
                    .child(button(
                        SharedString::from(format!("fa-no-{key}")),
                        "No",
                        false,
                        theme,
                        cx.listener(move |home, _, _, cx| home.fact(key, no.clone(), false, cx)),
                    )),
            )
            .into_any_element();
    }
    let card = {
        bubble(theme)
            .child(question)
            .when(!fact.saved.is_empty(), |card| {
                card.child(
                    div()
                        .text_size(px(12.5))
                        .text_color(theme.ink3)
                        .child(SharedString::from(fact.saved.clone())),
                )
            })
    };
    sid_row(theme, card).into_any_element()
}
