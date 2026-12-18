//! The card of a question that offers answers, as both desktop views draw it (docs/full-agent-harness.md §11 W3): the
//! question, why the run asks, its answers with the one it recommends first, and a row for the person's own words. The
//! panel and Full Agent each put it on their own surface, in their own colours and words, and send its answer their own
//! way; what it shows, and in what order, is the same in both.

use crate::named::Named as _;
use std::rc::Rc;

use gpui::{Context, Div, FontWeight, Rgba, SharedString, Window, div, prelude::*, px};

use crate::assets::sf_icon_w;

/// One answer of a card.
#[derive(Clone, Debug, PartialEq)]
pub struct CardChoice {
    pub label: SharedString,
    /// A line on what it means; empty when there is none.
    pub detail: SharedString,
    /// The answer the run recommends, and goes on with until the person answers.
    pub recommended: bool,
}

/// The colours a card is drawn in; each view gives its own.
#[derive(Clone, Copy)]
pub struct CardColors {
    pub ink: Rgba,
    pub muted: Rgba,
    pub accent: Rgba,
    /// Under the recommended answer.
    pub accent_soft: Rgba,
    pub line: Rgba,
    pub hover: Rgba,
    /// Under an answer: the card's own surface lies under the card, so an answer is lifted off it.
    pub surface: Rgba,
}

/// What a card says.
pub struct ChoiceCard<'a> {
    /// Tells this card's elements apart from every other's.
    pub key: &'a str,
    pub question: &'a str,
    /// Why the run asks, or why it recommends the answer it does.
    pub why: &'a str,
    pub choices: &'a [CardChoice],
    /// The card still asks: its answers can be picked.
    pub open: bool,
    /// The answer given, when one was; a card can close with none.
    pub answered: Option<&'a str>,
    /// The words of the recommended answer's tag ("Recommended").
    pub recommended: &'a str,
    /// The words of the row for the person's own answer ("Or type your own answer").
    pub other: &'a str,
    /// The person's own answer is being typed for this card now.
    pub typing: bool,
}

/// The answers in the order a card shows them: the recommended one first, the others as the run wrote them.
pub fn in_order(choices: &[CardChoice]) -> Vec<&CardChoice> {
    choices
        .iter()
        .filter(|choice| choice.recommended)
        .chain(choices.iter().filter(|choice| !choice.recommended))
        .collect()
}

/// The answer given, when it was the person's own words and not one of the card's answers.
fn own_words(card: &ChoiceCard<'_>) -> Option<String> {
    let answer = card.answered.filter(|answer| !answer.trim().is_empty())?;
    (!card
        .choices
        .iter()
        .any(|choice| choice.label.as_ref() == answer))
    .then(|| answer.to_owned())
}

/// The card's content, for the view to put on its own surface. A click on an answer calls `pick` with its label; a click
/// on the row for the person's own words calls `other`, which takes them to the view's field.
pub fn choice_card<V: 'static>(
    card: ChoiceCard<'_>,
    colors: CardColors,
    cx: &Context<V>,
    pick: impl Fn(&mut V, String, &mut Window, &mut Context<V>) + 'static,
    other: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
) -> Div {
    let pick = Rc::new(pick);
    let open = card.open && card.answered.is_none();
    let rows =
        in_order(card.choices)
            .into_iter()
            .enumerate()
            .map(|(at, choice)| {
                let chosen = card.answered == Some(choice.label.as_ref());
                let name = format!("{}-choice-{at}", card.key);
                let row = div()
                    .id(SharedString::from(name.clone()))
                    .named(move || name)
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .px(px(12.0))
                    .py(px(10.0))
                    .rounded(px(14.0))
                    .border_1()
                    .border_color(if choice.recommended || chosen {
                        colors.accent
                    } else {
                        colors.line
                    })
                    .bg(if choice.recommended && open {
                        colors.accent_soft
                    } else {
                        colors.surface
                    })
                    .when(!open && !chosen, |row| row.opacity(0.45))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(px(14.0))
                                    .line_height(px(20.0))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(colors.ink)
                                    .child(choice.label.clone()),
                            )
                            .when(choice.recommended, |line| {
                                line.child(
                                    div()
                                        .flex_none()
                                        .text_size(px(11.0))
                                        .line_height(px(14.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(colors.muted)
                                        .child(card.recommended.to_owned()),
                                )
                            })
                            .when(chosen, |line| {
                                line.child(sf_icon_w("check", 14.0, "2.4", colors.accent))
                            }),
                    )
                    .when(!choice.detail.is_empty(), |row| {
                        row.child(
                            div()
                                .text_size(px(12.0))
                                .line_height(px(16.0))
                                .text_color(colors.muted)
                                .child(choice.detail.clone()),
                        )
                    });
                if open {
                    let pick = pick.clone();
                    let label = choice.label.to_string();
                    row.cursor_pointer()
                        .hover(move |style| style.bg(colors.hover))
                        .on_click(cx.listener(move |view, _, window, cx| {
                            pick(view, label.clone(), window, cx)
                        }))
                } else {
                    row
                }
            });
    let mut body = div()
        .flex()
        .flex_col()
        .gap(px(10.0))
        .child(
            div()
                .text_size(px(16.0))
                .line_height(px(22.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors.ink)
                .child(SharedString::from(card.question.to_owned())),
        )
        .when(!card.why.is_empty(), |body| {
            body.child(
                div()
                    .text_size(px(13.0))
                    .line_height(px(19.0))
                    .text_color(colors.muted)
                    .child(SharedString::from(card.why.to_owned())),
            )
        })
        .children(rows);
    if open {
        let typing = card.typing;
        body = body.child(
            div()
                .id(SharedString::from(format!("{}-other", card.key)))
                .named({
                    let name = format!("{}-other", card.key);
                    move || name
                })
                .px(px(12.0))
                .py(px(10.0))
                .rounded(px(14.0))
                .border_1()
                .border_color(if typing { colors.accent } else { colors.line })
                .bg(colors.surface)
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(if typing { colors.ink } else { colors.muted })
                .cursor_pointer()
                .hover(move |style| style.bg(colors.hover))
                .child(SharedString::from(card.other.to_owned()))
                .on_click(cx.listener(move |view, _, window, cx| other(view, window, cx))),
        );
    } else if let Some(words) = own_words(&card) {
        body = body.child(
            div()
                .flex()
                .items_center()
                .gap(px(8.0))
                .px(px(12.0))
                .py(px(10.0))
                .rounded(px(14.0))
                .border_1()
                .border_color(colors.accent)
                .bg(colors.surface)
                .text_size(px(14.0))
                .line_height(px(20.0))
                .text_color(colors.ink)
                .child(div().flex_1().min_w_0().child(words))
                .child(sf_icon_w("check", 14.0, "2.4", colors.accent)),
        );
    }
    body
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(label: &str, recommended: bool) -> CardChoice {
        CardChoice {
            label: label.to_owned().into(),
            detail: SharedString::default(),
            recommended,
        }
    }

    fn labels(choices: &[CardChoice]) -> Vec<&str> {
        in_order(choices)
            .into_iter()
            .map(|choice| choice.label.as_ref())
            .collect()
    }

    #[test]
    fn the_recommended_answer_comes_first_and_the_others_keep_their_order() {
        let choices = [
            choice("Thu 10:00", false),
            choice("Fri 8:00", false),
            choice("Tue 9:30", true),
        ];
        assert_eq!(labels(&choices), ["Tue 9:30", "Thu 10:00", "Fri 8:00"]);
        let none = [choice("Blue", false), choice("Red", false)];
        assert_eq!(labels(&none), ["Blue", "Red"]);
    }

    #[test]
    fn an_answer_in_the_person_s_own_words_is_told_apart_from_a_picked_one() {
        let choices = [choice("Tue 9:30", true), choice("Thu 10:00", false)];
        let card = |answered| ChoiceCard {
            key: "q1",
            question: "Which slot?",
            why: "",
            choices: &choices,
            open: false,
            answered,
            recommended: "Recommended",
            other: "Or type your own answer",
            typing: false,
        };
        assert_eq!(own_words(&card(Some("Thu 10:00"))), None);
        assert_eq!(
            own_words(&card(Some("Friday afternoon"))).as_deref(),
            Some("Friday afternoon")
        );
        assert_eq!(own_words(&card(None)), None);
        assert_eq!(own_words(&card(Some("  "))), None);
    }
}
