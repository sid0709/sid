mod offers;
mod remembered;
#[cfg(test)]
mod tests;

pub(in crate::sidebar) use remembered::remembered;

use design_tokens::{Tokens, control, radius};
use gpui::{Context, Div, ElementId, FontWeight, SharedString, Stateful, div, prelude::*, px, rgb};

use crate::{
    address_bar::Submit,
    chrome::KeepsPress,
    icons::icon,
    lively::Palette,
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

/// A card of the chat, as the canvas draws one: warm, with a hairline, and a stronger one while
/// it waits for the person. A press on it is its own, and moves no window.
pub(in crate::sidebar) fn card(palette: Palette, decides: bool) -> Div {
    let tokens = Tokens::of(palette.dark);
    // The line takes the 14th point of the padding.
    div()
        .keeps_press()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(13.))
        .rounded(radius::CARD)
        .bg(tokens.panel)
        .border_1()
        .border_color(if decides {
            tokens.hairline_strong
        } else {
            tokens.hairline_card
        })
}

/// The system font's medium weighs 530, and a request for 500 falls back to regular.
const MEDIUM: FontWeight = FontWeight(530.);

/// What kind of card it is: a tile with its mark, and its name.
pub(in crate::sidebar) fn kind(
    glyph: &'static str,
    name: impl Into<SharedString>,
    palette: Palette,
) -> Div {
    let tokens = Tokens::of(palette.dark);
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_none()
                .size(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(7.))
                .bg(tokens.fill_hover)
                .child(icon(glyph, 14., palette.ink)),
        )
        .child(
            words(name, 12., 16., palette.ink)
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD),
        )
}

/// What a card says: 14 over 20.
fn prose(text: impl Into<SharedString>, color: u32) -> Div {
    words(text, 14., 20., color)
}

/// What a card asks: 16 over 22, in semibold.
pub(in crate::sidebar) fn question(text: impl Into<SharedString>, color: u32) -> Div {
    words(text, 16., 22., color).font_weight(FontWeight::SEMIBOLD)
}

/// Words of a card, in a size and its line.
fn words(text: impl Into<SharedString>, size: f32, line: f32, color: u32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(line))
        .text_color(rgb(color))
        .child(text.into())
}

/// The button: ink for the one button to press (`primary`), else the card's own with a control
/// line. An ink one that cannot be pressed yet is pale.
pub(in crate::sidebar) fn pill(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    primary: bool,
    height: f32,
    room: Option<f32>,
    enabled: bool,
    palette: Palette,
) -> Stateful<Div> {
    let tokens = Tokens::of(palette.dark);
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
        .rounded(radius::button(height))
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(MEDIUM)
        .child(words);
    if primary && enabled {
        pill.bg(tokens.primary)
            .text_color(tokens.on_primary)
            .cursor_pointer()
            .hover(move |style| style.bg(tokens.primary_hover))
            .active(|style| style.opacity(0.85))
    } else if primary {
        pill.bg(tokens.primary_disabled)
            .text_color(tokens.on_primary)
    } else {
        // The line takes a point of the padding.
        let pill = pill
            .px(px(13.))
            .border_1()
            .border_color(tokens.hairline_strong)
            .text_color(tokens.ink);
        if enabled {
            pill.cursor_pointer()
                .hover(move |style| style.bg(tokens.hover_ghost))
                .active(move |style| style.bg(tokens.fill_hover))
        } else {
            pill.opacity(control::DISABLED_OPACITY)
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
        .text_color(Tokens::of(palette.dark).ink_secondary)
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
        // What kind of card it is, and what the run does meanwhile.
        let head = kind(
            if self.keep_private {
                "lock-fill"
            } else {
                "question-bubble"
            },
            about.to_owned(),
            palette,
        )
        .when(self.waited && open, |head| {
            head.child(words(t("The run waits"), 12., 16., palette.subtle).flex_none())
        });
        let card = card(palette, open)
            .child(head)
            .child(question(self.question.text.clone(), palette.ink));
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
                                let answer = option.label.clone();
                                pill(
                                    SharedString::from(format!("sid-ask-{id}-option-{at}")),
                                    option.label.clone(),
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
        let tokens = Tokens::of(palette.dark);
        // The answer in the person's own words: a field with the button that sends it inside.
        let send = div()
            .id(("sid-ask-send", id))
            .flex_none()
            .size(px(32.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(radius::button(32.))
            .bg(if ready {
                tokens.primary
            } else {
                tokens.primary_disabled
            })
            .child(icon("send", 15., palette.surface))
            .when(ready, |send| {
                send.cursor_pointer().on_click(
                    cx.listener(move |browser, _, _, cx| browser.answer_ask(id, None, cx)),
                )
            });
        let field = div()
            .h(px(42.))
            .flex()
            .items_center()
            .gap(px(6.))
            .pl(px(12.))
            .pr(px(4.))
            .rounded(radius::FIELD)
            .bg(tokens.card)
            .border_1()
            .border_color(tokens.hairline_control)
            .text_size(px(14.))
            .line_height(px(18.))
            .on_action(cx.listener(move |browser, _: &Submit, _, cx| {
                browser.answer_ask(id, None, cx);
            }))
            .child(div().flex_1().min_w_0().child(self.field.clone()))
            .child(send);
        let tick = div()
            .size(px(18.))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.));
        let tick = if self.keep_private {
            tick.bg(tokens.primary)
                .child(icon("tick", 16., palette.surface))
        } else {
            tick.bg(tokens.card)
                .border(px(1.5))
                .border_color(tokens.hairline_strong)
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
        card = card.child(field).child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(keep)
                .child(div().flex_1())
                .child(
                    link(("sid-ask-skip", id), t("Skip"), palette)
                        .on_click(cx.listener(move |browser, _, _, cx| browser.skip_ask(id, cx))),
                ),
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
