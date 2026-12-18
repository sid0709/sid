//! A run's question that offers answers, in the panel: the card both desktop views draw (`agent_home::choice_card`),
//! on the panel's surface and in its words. A picked answer goes through the one rule of both views; the row for the
//! person's own words takes them to the panel's field, for this question.

use agent_home::{CardChoice, CardColors, ChoiceCard, choice_card};
use gpui::{Context, Div};
use sid_harness::run::{Choice, Question};

use crate::{lively::Palette, locale::t, window::BrowserWindow};

/// A question's answers as a card draws them.
pub(in crate::sidebar) fn card_choices(choices: &[Choice]) -> Vec<CardChoice> {
    choices
        .iter()
        .map(|choice| CardChoice {
            label: choice.label.clone().into(),
            detail: choice.detail.clone().into(),
            recommended: choice.recommended,
        })
        .collect()
}

/// The card of an open question, `typing` when its answer is being typed in the panel's field.
pub(super) fn card(
    question: &Question,
    typing: bool,
    palette: Palette,
    cx: &Context<BrowserWindow>,
) -> Div {
    let choices = card_choices(&question.options);
    let tokens = design_tokens::Tokens::of(palette.dark);
    let colors = CardColors {
        ink: tokens.ink,
        muted: tokens.ink_secondary,
        accent: tokens.ink,
        accent_soft: tokens.card,
        line: tokens.hairline_card,
        hover: tokens.hover_ghost,
        surface: tokens.card,
    };
    let picked = question.id.clone();
    let own = question.id.clone();
    choice_card(
        ChoiceCard {
            key: &format!("sid-choice-{}", question.id),
            question: &question.text,
            why: &question.why,
            choices: &choices,
            open: true,
            answered: None,
            recommended: t("Recommended"),
            other: t("Or type your own answer"),
            typing,
        },
        colors,
        cx,
        move |browser: &mut BrowserWindow, label, _, cx| {
            browser.answer_agent(&picked, label, None, cx)
        },
        move |browser: &mut BrowserWindow, window, cx| {
            browser.answer_in_own_words(&own, window, cx)
        },
    )
}
