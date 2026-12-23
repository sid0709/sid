//! The conversation (docs/full-agent-harness.md): the lines of the mission picked, as the harness keeps them
//! in its snapshot, as the panel draws them. The person's words in a bubble, Sid's beside his mark, each question
//! (its card while it is open, Sid's words once it is not), an answer offered to keep, a yes-or-no, a picture, the
//! answer a search drafted, the pages an answer drew on, the pieces worked on side by side (`crew.rs`), the files handed
//! over and made (`files.rs`). The lines of a run's work are on its card (`run.rs`), which comes after the person's first
//! words.

use std::{collections::HashMap, rc::Rc};

use crate::named::Named as _;
use design_tokens::radius;
use gpui::{
    AnyElement, ClipboardItem, Context, Div, FontWeight, IntoElement, ObjectFit, SharedString,
    Window, div, img, prelude::*, px, relative,
};
use sid_harness::mission::{Draft, DraftState, How, Line, Source};

use super::{
    asks, files,
    parts::{link, sid},
    run,
};
use crate::{AgentHome, home::Shown, markdown, theme::SfTheme};

/// The lines of the mission, drawn.
pub(super) fn entries(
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
    // The run's card comes after the person's first words.
    let mut ran = false;
    // The words that come next only name the files over them.
    let mut named = false;
    for (at, line) in lines.iter().enumerate() {
        match line {
            Line::Person { text } => {
                if !std::mem::take(&mut named) {
                    out.push(person(text, theme).into_any_element());
                }
                if !ran && run::wanted(mission) {
                    ran = true;
                    out.push(run::render(home, mission, theme, cx).into_any_element());
                }
            }
            Line::Sid { text } => {
                // The last words of a run say how it ended, unless the mission is words alone.
                let ended = lines[at + 1..]
                    .iter()
                    .find(|next| !matches!(next, Line::Sources { .. } | Line::File { .. }))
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
                            .id(("fa-picture", at))
                            .pl(px(32.))
                            .cursor_pointer()
                            .on_click(cx.listener({
                                let path = path.clone();
                                move |_, _, _, cx| {
                                    cx.emit(crate::LiveRequest::Picture {
                                        mission: key,
                                        path: path.clone(),
                                    });
                                }
                            }))
                            .child(
                                img(picture.clone())
                                    .w_full()
                                    .max_h(px(260.))
                                    .rounded(radius::FIELD)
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
            Line::Crew { crew } => {
                out.push(
                    super::crew::render(home, mission, at, crew, theme, cx).into_any_element(),
                );
            }
            Line::Given { files, alone } => {
                named = *alone;
                out.push(files::given(mission, at, files, theme, cx).into_any_element());
            }
            Line::File { file } => {
                out.push(files::made(home, mission, at, file, theme, cx).into_any_element());
            }
        }
    }
    if !ran && run::wanted(mission) {
        out.insert(0, run::render(home, mission, theme, cx).into_any_element());
    }
    if mission.card.can_continue {
        out.push(asks::handoff(key, theme, cx).into_any_element());
    }
    out
}

/// What the person said: a bubble at the right.
fn person(text: &str, theme: SfTheme) -> Div {
    div().w_full().flex().justify_end().child(
        div()
            .max_w(relative(0.88))
            .px(px(14.))
            .py(px(9.))
            .rounded(px(18.))
            .bg(theme.t.fill_track)
            .text_size(px(14.))
            .line_height(px(20.))
            .child(SharedString::from(text.to_owned())),
    )
}

/// Sid's mark beside what he says or asks.
pub(super) fn sid_row(_: SfTheme, content: Div) -> Div {
    div()
        .w_full()
        .flex()
        .items_start()
        .gap(px(10.))
        .child(sid(22.))
        .child(content.flex_1())
}

/// What Sid says: words in a column, with no surface of their own.
pub(super) fn bubble(_: SfTheme) -> Div {
    div().min_w_0().flex().flex_col().gap(px(6.))
}

/// The words that put an answer on the clipboard.
fn copy(
    at: (u64, usize),
    text: &str,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement + use<> {
    let text = text.to_owned();
    div().flex().child(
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
        muted: theme.ink2.into(),
        link: theme.t.link.into(),
        code: theme.t.fill_chip.into(),
        rule: theme.hair.into(),
        size: 14.,
        line: 22.,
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
                    .text_size(px(12.))
                    .line_height(px(16.))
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
                    .text_size(px(12.))
                    .line_height(px(16.))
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

/// The pages an answer drew on, as small buttons; each opens in the browser.
fn drew_on(at: (u64, usize), sources: &[Source], theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let t = theme.t;
    div()
        .pl(px(32.))
        .flex()
        .flex_wrap()
        .gap(px(6.))
        .children(sources.iter().enumerate().map(|(nth, source)| {
            let address = source.url.clone();
            let label = if source.label.is_empty() {
                &source.url
            } else {
                &source.label
            };
            div()
                .id(SharedString::from(format!(
                    "fa-source-{}-{}-{nth}",
                    at.0, at.1
                )))
                .named(move || format!("fa-source-{}-{}-{nth}", at.0, at.1))
                .max_w_full()
                .h(px(26.))
                .px(px(10.))
                .flex()
                .items_center()
                .rounded(radius::button(26.))
                .border_1()
                .border_color(t.hairline_control)
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.ink2)
                .cursor_pointer()
                .hover(move |style| style.bg(t.hover_ghost))
                .child(
                    div()
                        .truncate()
                        .child(SharedString::from(format!("{}. {label}", nth + 1))),
                )
                .on_click(cx.listener(move |home, _, _, cx| home.open_link(address.clone(), cx)))
        }))
}
