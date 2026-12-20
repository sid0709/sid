//! The page (docs/full-agent-harness.md §12.4): the card in the middle of the screen. While a mission is shown it
//! holds the mission's tab as its run last saw it, with what the agent is doing said over it, and a ring in the
//! mark's colours round it while the mission works. Before any mission is shown it is the desk: what comes next in the
//! person's day, and a few things to begin with.

use crate::named::Named as _;
use design_tokens::{AGENT_MARK, full, radius, shadow};
use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ObjectFit, SharedString, div, img,
    linear_color_stop, linear_gradient, prelude::*, px,
};
use sid_harness::mission::{
    agenda::{Item, Section},
    board::Standing,
};

use super::{
    parts::{button, sid},
    rail::{self, Act, actions, now_ms, offset},
};
use crate::{AgentHome, assets::sf_icon, home::Shown, theme::SfTheme, when};

/// A few ways to begin, on the desk: what each is, why, and what the button says. The first two are sent as they
/// are, the last is finished by the person.
const STARTERS: [(&str, &str, &str, &str, bool); 3] = [
    (
        "What can you do?",
        "See what I can take off your hands, and how I work in your tabs.",
        "Sid",
        "Ask",
        true,
    ),
    (
        "Summarize this morning’s news",
        "The headlines you would read, in a few lines, with where each came from.",
        "N",
        "Start",
        true,
    ),
    (
        "Remind me to ",
        "Tell me what and when, and I will put it in your day.",
        "R",
        "Write it",
        false,
    ),
];

/// The page's place: the card, with its ring behind it while the mission shown works.
pub(super) fn render(home: &AgentHome, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let shown = home.shown();
    let working = shown.is_some_and(|mission| mission.card.standing == Standing::Working);
    let inner = match shown {
        Some(mission) => {
            mission_page(mission, super::pointer::cursor(home, mission), theme).into_any_element()
        }
        None => desk(home, theme, cx).into_any_element(),
    };
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .when(working, |slot| slot.child(ring()))
        .child(inner)
}

/// The mark's colours round the page, as the canvas draws the ring of a page an agent works in.
fn ring() -> Div {
    let ring = f32::from(full::RING);
    div()
        .absolute()
        .top(px(-ring))
        .left(px(-ring))
        .right(px(-ring))
        .bottom(px(-ring))
        .rounded(px(19.))
        .bg(linear_gradient(
            135.,
            linear_color_stop(AGENT_MARK[0], 0.),
            linear_color_stop(AGENT_MARK[3], 1.),
        ))
}

/// The card itself.
fn card(theme: SfTheme) -> Div {
    div()
        .absolute()
        .inset_0()
        .rounded(radius::CARD)
        .bg(theme.card)
        .shadow(shadow(theme.t.pane_edge))
        .overflow_hidden()
}

/// A mission's tab as its run last saw it, and where there is none yet, what the mission is and where it stands.
fn mission_page(mission: &Shown, cursor: Option<AnyElement>, theme: SfTheme) -> impl IntoElement {
    let key = mission.key;
    let card_ = &mission.card;
    let taken = card_.standing == Standing::Taken;
    let said = match card_.standing {
        Standing::Taken => "You are driving this tab".to_owned(),
        Standing::NeedsYou => "Waiting for you".to_owned(),
        _ if card_.step.is_empty() => String::new(),
        _ => card_.step.clone(),
    };
    let live = matches!(
        card_.standing,
        Standing::Working | Standing::NeedsYou | Standing::Taken
    );
    card(theme)
        .id(("fa-page", key))
        .named(move || format!("fa-page-{key}"))
        .when(taken, |page| {
            page.border_2().border_color(theme.t.waiting_dot)
        })
        .child(
            match mission.page.clone().or_else(|| mission.preview.clone()) {
                // GPUI clips no child to its parent's round corners: the inside is rounded as the card is.
                Some(picture) => div()
                    .size_full()
                    .rounded(radius::CARD)
                    .bg(theme.t.panel)
                    .child(img(picture).size_full().object_fit(ObjectFit::Contain)),
                None => div()
                    .size_full()
                    .rounded(radius::CARD)
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(10.))
                    .px(px(32.))
                    .bg(theme.t.panel)
                    .child(sid(40.))
                    .child(
                        div()
                            .max_w(px(420.))
                            .text_size(px(18.))
                            .line_height(px(24.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_center()
                            .child(SharedString::from(mission.snapshot.title.clone())),
                    )
                    .child(
                        div()
                            .max_w(px(420.))
                            .text_size(px(14.))
                            .line_height(px(20.))
                            .text_color(theme.ink2)
                            .text_center()
                            .child(if live {
                                "Sid has not looked at a page yet."
                            } else {
                                "No page was kept for this mission."
                            }),
                    ),
            },
        )
        // Sid's cursor over the tab, under the words of what he does.
        .children(cursor)
        .when(live && !said.is_empty(), |page| {
            page.child(says(said, theme))
        })
}

/// What the agent is doing, over the page's foot: a pill of ink with the mark.
fn says(words: String, theme: SfTheme) -> Div {
    div()
        .absolute()
        .left(px(16.))
        .bottom(px(16.))
        .max_w(px(480.))
        .h(px(32.))
        .pl(px(8.))
        .pr(px(14.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded_full()
        .bg(theme.t.primary)
        .text_color(theme.t.on_primary)
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .child(sid(18.))
        .child(div().truncate().child(SharedString::from(words)))
}

/// The desk: where no mission is shown.
fn desk(home: &AgentHome, theme: SfTheme, cx: &Context<AgentHome>) -> impl IntoElement {
    let (now, off) = (now_ms(), offset());
    let hour = when::minute_today(now, now, off).map_or(9, |minute| (minute / 60.0) as u32);
    let hello = match hour {
        0..=11 => "Good morning",
        12..=17 => "Good afternoon",
        _ => "Good evening",
    };
    let day = &home.day.items;
    let upcoming: Vec<&Item> = day
        .iter()
        .filter(|item| item.section == Section::Upcoming)
        .collect();
    let waiting = day
        .iter()
        .filter(|item| item.section == Section::NeedsYou)
        .count();
    let sub = match (upcoming.len(), waiting) {
        (0, 0) => "Nothing is planned. Hand me a task, or ask me something.".to_owned(),
        (more, 0) => format!("{more} to come in your day. Hand me a task, or ask me something."),
        (_, waiting) => {
            format!("{waiting} waiting for you, on the left. Hand me a task, or ask me something.")
        }
    };
    let next = upcoming
        .iter()
        .find(|item| item.at_ms.is_some_and(|at| at + 5 * 60_000 >= now))
        .or(upcoming.first())
        .copied();
    let later: Vec<&Item> = upcoming
        .iter()
        .copied()
        .filter(|item| next.is_none_or(|next| next.key() != item.key()))
        .take(4)
        .collect();
    card(theme)
        .id("fa-desk")
        .named(|| "fa-desk".into())
        .overflow_y_scroll()
        .px(px(28.))
        .pt(px(26.))
        .pb(px(24.))
        .flex()
        .flex_col()
        .gap(px(22.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(28.))
                        .line_height(px(34.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(hello),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .text_color(theme.ink2)
                        .child(SharedString::from(sub)),
                ),
        )
        .child(
            div()
                .flex()
                .items_start()
                .gap(px(18.))
                .child(
                    div()
                        .flex_none()
                        .w(px(236.))
                        .flex()
                        .flex_col()
                        .gap(px(14.))
                        .children(next.map(|item| next_up(item, now, off, theme, cx)))
                        .when(!later.is_empty(), |column| {
                            column.child(later_today(&later, off, theme))
                        }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(
                            div()
                                .px(px(2.))
                                .text_size(px(12.))
                                .line_height(px(16.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink2)
                                .child("I could start on"),
                        )
                        .children(
                            STARTERS
                                .into_iter()
                                .enumerate()
                                .map(|(at, starter)| suggestion(at, starter, theme, cx)),
                        ),
                ),
        )
}

/// What comes next in the day, with the one thing to do about it.
fn next_up(
    item: &Item,
    now: u64,
    off: time::UtcOffset,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let at = item.at_ms.unwrap_or(now);
    let t = theme.t;
    let act = actions(item, now, off).into_iter().next();
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .p(px(14.))
        .rounded(radius::CARD)
        .bg(t.panel)
        .border_1()
        .border_color(t.hairline_card)
        .child(
            div()
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.ink2)
                .child("Next up"),
        )
        .child(
            div()
                .text_size(px(24.))
                .line_height(px(30.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(when::clock(at, off))),
        )
        .child(
            div()
                .text_size(px(15.))
                .line_height(px(21.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(item.title.clone())),
        )
        .child(
            div()
                .text_size(px(13.))
                .line_height(px(18.))
                .text_color(theme.ink2)
                .child(SharedString::from(rail::meta_of(item, now, off))),
        )
        .children(act.map(|(words, act, _)| {
            let label = if matches!(act, Act::Prepare(_)) {
                "Prep me for it"
            } else {
                words
            };
            div().mt(px(4.)).flex().child(rail::act_button(
                &item.key(),
                &item.source,
                label,
                act,
                false,
                theme,
                cx,
            ))
        }))
}

/// The rest of what is to come.
fn later_today(items: &[&Item], off: time::UtcOffset, theme: SfTheme) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .px(px(2.))
                .pb(px(6.))
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.ink2)
                .child("Later"),
        )
        .children(items.iter().map(|item| {
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(6.))
                .py(px(6.))
                .child(
                    div()
                        .flex_none()
                        .w(px(38.))
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink2)
                        .child(SharedString::from(
                            item.at_ms
                                .map(|at| when::clock(at, off))
                                .unwrap_or_default()
                                .replace(" AM", "")
                                .replace(" PM", ""),
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(13.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(SharedString::from(item.title.clone())),
                )
        }))
}

/// One thing to begin with: what it is, why, and the button that begins it.
fn suggestion(
    at: usize,
    (words, why, tile, cta, whole): (&'static str, &'static str, &'static str, &'static str, bool),
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let t = theme.t;
    let title = if whole {
        words.to_owned()
    } else {
        format!("{}…", words.trim_end())
    };
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .p(px(14.))
        .rounded(radius::CARD)
        .border_1()
        .border_color(t.hairline_card)
        .child(
            div()
                .flex_none()
                .size(px(36.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .justify_center()
                .bg(t.tile)
                .child(if tile == "Sid" {
                    sf_icon("sid", 18., t.ink_icon).into_any_element()
                } else {
                    sf_icon(if tile == "N" { "doc" } else { "bell" }, 18., t.ink_icon)
                        .into_any_element()
                }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(15.))
                        .line_height(px(21.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(SharedString::from(title)),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(19.))
                        .text_color(theme.ink2)
                        .child(why),
                ),
        )
        .child(button(
            format!("fa-starter-{at}"),
            cta,
            true,
            theme,
            cx.listener(move |home, _, window, cx| {
                if whole {
                    home.start(words, cx);
                } else {
                    home.prepare_for(words.to_owned(), window, cx);
                }
            }),
        ))
}
