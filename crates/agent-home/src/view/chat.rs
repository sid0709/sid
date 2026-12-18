//! The conversation (docs/full-agent-harness.md §12.4): the lines of the mission picked, as the harness keeps them
//! in its snapshot. The person's words, Sid's, each question (its card while it is open, Sid's words once it is
//! not), an answer offered to keep, a yes-or-no, a picture, the answer a search drafted, the pages an answer drew
//! on. The lines of a run's work are on its mission's card, not here.

use std::{collections::HashMap, rc::Rc};

use gpui::{
    AnyElement, ClipboardItem, Context, Div, FontWeight, IntoElement, ObjectFit, SharedString,
    Window, div, img, prelude::*, px,
};
use sid_harness::mission::{Draft, DraftState, How, Line, Source, board::Standing};

use super::{
    asks,
    parts::{button, link, panel, pill, sid},
};
use crate::{AgentHome, home::Shown, markdown, theme::SfTheme};

/// How wide what is said gets.
const WIDE: f32 = 560.0;

/// The conversation of the mission shown; none while the person begins a new one.
pub(super) fn render(
    home: &AgentHome,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Option<Div> {
    let mission = home.shown()?;
    let key = mission.key;
    Some(
        panel(theme)
            .flex_shrink()
            .min_h(px(120.))
            .child(
                div()
                    .flex_none()
                    .h(px(48.))
                    .px(px(18.))
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .border_b_1()
                    .border_color(theme.hair)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(mission.snapshot.title.clone())),
                    )
                    .child(standing(mission.card.standing, theme))
                    .child(button(
                        "fa-new-mission",
                        "New mission",
                        false,
                        theme,
                        cx.listener(|home, _, window, cx| home.new_mission(window, cx)),
                    )),
            )
            .child(
                div()
                    .id(("fa-chat", key))
                    .track_scroll(&home.chat_scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px(px(18.))
                    .pt(px(16.))
                    .pb(px(14.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .children(entries(home, mission, theme, window, cx)),
            ),
    )
}

/// How a mission stands, in a pill.
pub(super) fn standing(standing: Standing, theme: SfTheme) -> Div {
    let (words, bg, ink) = match standing {
        Standing::Idle => ("New", theme.raise, theme.ink2),
        Standing::Working => ("Working", theme.accs, theme.act),
        Standing::NeedsYou => ("Needs you", theme.acc, theme.on),
        Standing::Taken => ("You’re driving", theme.warn_soft, theme.warn),
        Standing::Done => ("Done", theme.ok_soft, theme.ok),
        Standing::Failed => ("Could not finish", theme.raise, theme.ink2),
        Standing::Stopped => ("Stopped", theme.raise, theme.ink2),
    };
    pill(words, bg, ink)
}

fn entries(
    home: &AgentHome,
    mission: &Shown,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Vec<AnyElement> {
    let key = mission.key;
    let lines = &mission.snapshot.lines;
    let mut out: Vec<AnyElement> = Vec::new();
    // The same yes-or-no asked again is another one: each of its lines shows its own.
    let mut asked_before: HashMap<&str, usize> = HashMap::new();
    for (at, line) in lines.iter().enumerate() {
        match line {
            Line::Person { text } => out.push(person(text, theme).into_any_element()),
            Line::Sid { text } => {
                // The last words of a run say how it ended, unless the mission is words alone.
                let ended = lines[at + 1..]
                    .iter()
                    .find(|next| !matches!(next, Line::Sources { .. }))
                    .and_then(|next| match next {
                        Line::Took { how, .. } => Some(*how),
                        _ => None,
                    });
                let answer = ended.is_some() || mission.card.talk;
                let tag = ended.filter(|_| !mission.card.talk);
                let said = said((key, at), text, tag, answer, &home.links, theme, cx);
                out.push(said.into_any_element());
            }
            Line::Ask { ask } => {
                if let Some(ask) = mission.snapshot.asks.iter().find(|known| known.id == *ask) {
                    out.extend(asks::ask(home, mission, ask, theme, window, cx));
                }
            }
            Line::Offer { ids } => {
                let offers = mission
                    .snapshot
                    .offers
                    .iter()
                    .filter(|offer| ids.contains(&offer.id));
                out.extend(offers.filter_map(|offer| asks::offer(key, offer, theme, cx)));
            }
            Line::Fact { question } => {
                let before = asked_before.entry(question.as_str()).or_insert(0);
                let same = mission
                    .snapshot
                    .facts
                    .iter()
                    .filter(|fact| fact.question == *question);
                out.extend(
                    same.clone()
                        .nth(*before)
                        .map(|fact| asks::fact(key, fact, theme, cx)),
                );
                *before += 1;
            }
            Line::Picture { path } => {
                if let Some(picture) = home.pictures.get(path) {
                    out.push(
                        div()
                            .pl(px(32.))
                            .child(
                                img(picture.clone())
                                    .max_w(px(460.))
                                    .w_full()
                                    .max_h(px(345.))
                                    .rounded(px(14.))
                                    .object_fit(ObjectFit::Contain),
                            )
                            .into_any_element(),
                    );
                }
            }
            Line::Draft { draft } => {
                let drafted = drafted((key, at), draft, &home.links, theme, cx);
                out.extend(drafted.map(IntoElement::into_any_element));
            }
            Line::Sources { sources } => {
                out.push(drew_on((key, at), sources, theme, cx).into_any_element());
            }
            Line::Remembered { memories } => {
                out.extend(super::remembered::remembered(key, memories, theme, cx))
            }
            // A run's work is on its card, and how long it took is the card's too.
            Line::Step { .. } | Line::Note { .. } | Line::Resource { .. } | Line::Took { .. } => {}
        }
    }
    if mission.card.can_continue {
        out.push(asks::handoff(key, theme, cx).into_any_element());
    }
    out
}

/// What the person said.
fn person(text: &str, theme: SfTheme) -> Div {
    div().w_full().flex().justify_end().child(
        div()
            .max_w_4_5()
            .px(px(14.))
            .py(px(9.))
            .rounded_tl(px(18.))
            .rounded_tr(px(18.))
            .rounded_bl(px(18.))
            .rounded_br(px(6.))
            .bg(theme.acc)
            .text_color(theme.on)
            .child(SharedString::from(text.to_owned())),
    )
}

/// Sid's mark beside what he says or asks.
pub(super) fn sid_row(theme: SfTheme, content: Div) -> Div {
    div()
        .w_full()
        .flex()
        .items_start()
        .gap(px(10.))
        .child(sid(22., theme))
        .child(content)
}

/// The surface of what Sid says.
pub(super) fn bubble(theme: SfTheme) -> Div {
    div()
        .min_w_0()
        .max_w(px(WIDE))
        .flex()
        .flex_col()
        .gap(px(3.))
        .px(px(14.))
        .py(px(9.))
        .rounded_tl(px(6.))
        .rounded_tr(px(18.))
        .rounded_bl(px(18.))
        .rounded_br(px(18.))
        .bg(theme.card)
        .border_1()
        .border_color(theme.hair)
}

/// The words that put an answer on the clipboard.
fn copy(
    at: (u64, usize),
    text: &str,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement + use<> {
    let text = text.to_owned();
    div().flex().justify_end().child(
        link(
            SharedString::from(format!("fa-copy-{}-{}", at.0, at.1)),
            "Copy",
            theme,
            cx.listener(move |home, _, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
                home.say("Copied", cx);
            }),
        )
        .text_color(theme.ink3),
    )
}

/// Sid's words as he wrote them, in Markdown: lists, strong words, code and the rest drawn as they are meant. A
/// link in them opens in the browser.
fn written(text: &str, links: &markdown::Links, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let look = markdown::Look {
        muted: theme.ink3.into(),
        link: theme.act.into(),
        code: theme.raise.into(),
        rule: theme.hair.into(),
        size: 14.,
        line: 20.,
    };
    let open: markdown::Open =
        Rc::new(cx.listener(|home, address: &str, _, cx| home.open_link(address.to_owned(), cx)));
    let mut words = |piece| markdown::plain(piece, links, &open);
    markdown::draw(&markdown::parse(text), &look, &mut words)
}

/// What Sid said. When these are a run's last words, how it ended is said over them; an answer can be copied.
fn said(
    at: (u64, usize),
    text: &str,
    ended: Option<How>,
    answer: bool,
    links: &markdown::Links,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let tag = ended.map(|how| match how {
        How::Done => ("Mission complete", theme.ok),
        How::Failed => ("Could not finish", theme.ink2),
        How::Stopped => ("Mission stopped", theme.ink2),
    });
    let answer = answer && !matches!(ended, Some(How::Stopped));
    sid_row(
        theme,
        bubble(theme)
            .children(tag.map(|(words, ink)| {
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .child(words)
            }))
            .child(written(text, links, theme, cx))
            .when(answer, |bubble| bubble.child(copy(at, text, theme, cx))),
    )
}

/// The answer a web search drafted: while it is written and checked on its page, and once the page held it, when
/// it is the run's answer. One the page did not settle is left out: the run's own answer follows it.
fn drafted(
    at: (u64, usize),
    draft: &Draft,
    links: &markdown::Links,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Option<Div> {
    let (note, settled) = match draft.state {
        DraftState::Writing => ("Drafting an answer from a web search", false),
        DraftState::Checking => ("Checking this answer on its page", false),
        DraftState::Confirmed => ("Checked on its page", true),
        DraftState::Unconfirmed | DraftState::Stopped => return None,
    };
    Some(sid_row(
        theme,
        bubble(theme)
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if settled { theme.ok } else { theme.ink3 })
                    .child(note),
            )
            .when(!draft.answer.is_empty(), |bubble| {
                bubble.child(
                    div()
                        .when(!settled, |words| words.text_color(theme.ink2))
                        .child(written(&draft.answer, links, theme, cx)),
                )
            })
            .when(settled, |bubble| {
                bubble.child(copy(at, &draft.answer, theme, cx))
            }),
    ))
}

/// The pages an answer drew on; each opens in the browser.
fn drew_on(at: (u64, usize), sources: &[Source], theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    div()
        .pl(px(32.))
        .max_w(px(WIDE + 32.0))
        .flex()
        .flex_col()
        .items_start()
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.ink3)
                .child("Sources"),
        )
        .children(sources.iter().enumerate().map(|(nth, source)| {
            let address = source.url.clone();
            let label = if source.label.is_empty() {
                &source.url
            } else {
                &source.label
            };
            link(
                SharedString::from(format!("fa-source-{}-{}-{nth}", at.0, at.1)),
                SharedString::from(format!("{}. {label}", nth + 1)),
                theme,
                cx.listener(move |home, _, _, cx| home.open_link(address.clone(), cx)),
            )
            .max_w_full()
            .truncate()
            .font_weight(FontWeight::MEDIUM)
        }))
}
