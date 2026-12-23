//! A mission's run, as a card in the conversation (docs/full-agent-harness.md), drawn from what the harness says
//! of it (`board::Card`): the stages of its plan with the one it is at, what it does now, and the trail of its work
//! with what was used at each line. How long it has gone and what it has cost, which the window counts, stand beside
//! how it stands. A mission of words alone has none.

use design_tokens::{AGENT_MARK, radius, text};
use gpui::{AnyElement, Context, Div, FontWeight, IntoElement, SharedString, div, prelude::*, px};
use sid_harness::{
    milestones::State,
    mission::board::{Standing, Step},
};

use super::{dock::status, parts::link};
use crate::{AgentHome, assets::sf_icon_w, home::Shown, named::Named as _, theme::SfTheme};

/// Whether the mission has a run to show.
pub(super) fn wanted(mission: &Shown) -> bool {
    !mission.card.talk
        && (!mission.card.stages.is_empty()
            || !mission.card.trail.is_empty()
            || mission.card.standing.is_live())
}

pub(super) fn render(
    home: &AgentHome,
    mission: &Shown,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let t = theme.t;
    let key = mission.key;
    let card = &mission.card;
    let trail_open = home.trail == Some(key);
    let live = card.standing.is_live();
    div()
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(14.))
        .rounded(radius::CARD)
        .bg(t.panel)
        .border_1()
        .border_color(t.hairline_card)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .flex_none()
                        .size(px(22.))
                        .rounded(px(7.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(t.fill_hover)
                        .child(sf_icon_w("spark", 13., "2", t.ink_icon)),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Mission"),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(t.ink_tertiary)
                        .child(SharedString::from(status(mission))),
                )
                .children(mission.count.clone().map(|count| {
                    text::steady(div())
                        .named(move || format!("fa-count-{key}"))
                        .flex_none()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.ink_secondary)
                        .child(count)
                })),
        )
        .child(
            div()
                .text_size(px(16.))
                .line_height(px(22.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(SharedString::from(mission.snapshot.title.clone())),
        )
        .when(!card.stages.is_empty(), |run| {
            run.child(stages(mission, theme))
        })
        .when(
            card.stages.is_empty() && live && !card.step.is_empty(),
            |run| {
                run.child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(19.))
                        .text_color(theme.ink2)
                        .child(SharedString::from(card.step.clone())),
                )
            },
        )
        .when(trail_open && !card.trail.is_empty(), |run| {
            run.child(trail(&card.trail, theme))
        })
        .when(!card.trail.is_empty(), |run| {
            run.child(div().flex().child(link(
                SharedString::from(format!("fa-trail-{key}")),
                if trail_open {
                    "Hide the trail"
                } else {
                    "Show the trail"
                },
                theme,
                cx.listener(move |home, _, _, cx| home.toggle_trail(key, cx)),
            )))
        })
}

/// The stages of the plan, each with a mark of how it stands; under the one the run is at, what it does now.
fn stages(mission: &Shown, theme: SfTheme) -> Div {
    let t = theme.t;
    let card = &mission.card;
    let now = if mission.card.standing == Standing::Taken {
        "Sid waits until you give the tab back".to_owned()
    } else if mission.card.standing == Standing::NeedsYou {
        "Waiting for you in the conversation".to_owned()
    } else {
        card.step.clone()
    };
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .children(card.stages.iter().map(|stage| {
            let marker = match stage.state {
                State::Done => div()
                    .size(px(18.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(t.success_wash)
                    .child(sf_icon_w("check", 11., "2.6", t.success)),
                State::Now => div()
                    .size(px(18.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .border_2()
                    .border_color(AGENT_MARK[3])
                    .child(div().size(px(6.)).rounded_full().bg(AGENT_MARK[3])),
                State::Failed => div()
                    .size(px(18.))
                    .rounded_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(t.waiting_wash)
                    .text_size(px(11.))
                    .line_height(px(11.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(t.waiting)
                    .child("!"),
                State::Waiting => div()
                    .size(px(18.))
                    .rounded_full()
                    .border_2()
                    .border_color(t.hairline_strong),
            };
            let now_here = stage.state == State::Now;
            div()
                .flex()
                .items_start()
                .gap(px(10.))
                .child(div().flex_none().pt(px(1.)).child(marker))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(px(14.))
                                .line_height(px(20.))
                                .font_weight(if now_here {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(if stage.state == State::Waiting {
                                    t.ink_secondary
                                } else {
                                    t.ink
                                })
                                .child(SharedString::from(stage.title.clone())),
                        )
                        .when(now_here && !now.is_empty(), |text| {
                            text.child(
                                div()
                                    .text_size(px(13.))
                                    .line_height(px(19.))
                                    .text_color(theme.ink2)
                                    .child(SharedString::from(now.clone())),
                            )
                        }),
                )
        }))
}

/// The lines of the run's work, each with what was used at it.
fn trail(steps: &[Step], theme: SfTheme) -> Div {
    let t = theme.t;
    let last = steps.len().saturating_sub(1);
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(steps.iter().enumerate().map(|(at, step)| {
            let chips: Vec<AnyElement> = step
                .used
                .iter()
                .map(|used| {
                    div()
                        .h(px(24.))
                        .px(px(9.))
                        .flex()
                        .items_center()
                        .rounded_full()
                        .border_1()
                        .border_color(t.hairline_strong)
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(theme.ink2)
                        .child(SharedString::from(used.title.clone()))
                        .into_any_element()
                })
                .collect();
            div()
                .flex()
                .items_start()
                .gap(px(10.))
                .text_size(px(13.))
                .line_height(px(19.))
                .child(
                    div()
                        .flex_none()
                        .size(px(9.))
                        .mt(px(5.))
                        .rounded_full()
                        .border(px(2.))
                        .border_color(AGENT_MARK[3])
                        .when(!(step.now && at == last), |dot| dot.bg(AGENT_MARK[3])),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .when(!step.text.is_empty(), |body| {
                            body.child(SharedString::from(step.text.clone()))
                        })
                        .when(!chips.is_empty(), |body| {
                            body.child(div().flex().flex_wrap().gap(px(4.)).children(chips))
                        }),
                )
        }))
}
