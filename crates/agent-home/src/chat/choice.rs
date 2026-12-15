//! A question of the run that offers answers, in Full Agent's chat: the card both desktop views draw
//! (`cards::choice_card`), in Full Agent's colours. A picked answer is the question's answer; the row for the person's
//! own words takes them to the prompt, for this question.

use gpui::{Context, Div};

use crate::{
    AgentHome,
    cards::{CardChoice, CardColors, ChoiceCard, choice_card},
    theme::SfTheme,
};

/// The card of the question asked in chat message `message`: open or answered as `(open, answered)` say.
#[allow(clippy::too_many_arguments)]
pub(super) fn question(
    home: &AgentHome,
    message: usize,
    prompt: &str,
    why: &str,
    cards: &[CardChoice],
    (open, answered): (bool, Option<&str>),
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let card = ChoiceCard {
        key: &format!("q-card-{message}"),
        question: prompt,
        why,
        choices: cards,
        open,
        answered,
        recommended: "Recommended",
        other: "Or type your own answer",
        typing: home.answering_card() == Some(message),
    };
    let colors = CardColors {
        ink: theme.ink,
        muted: theme.ink3,
        accent: theme.acc,
        accent_soft: theme.accs,
        line: theme.brd,
        hover: theme.hair,
    };
    choice_card(
        card,
        colors,
        cx,
        move |view: &mut AgentHome, label, window, cx| {
            view.answer_question(message, label, window, cx)
        },
        move |view: &mut AgentHome, window, cx| view.answer_in_own_words(message, window, cx),
    )
}
