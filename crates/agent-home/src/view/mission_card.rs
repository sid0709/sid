//! A mission's card (docs/full-agent-harness.md §12.4), drawn from what the harness says of it (`board::Card`): how
//! it stands, the stages of its plan and the step it is at, and when it is the one open, its tab as the run last saw
//! it with what the person may do there (take it over, give it back, continue, stop), and its trail. A mission that
//! ended shows its last words.

use crate::named::Named as _;
use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, ObjectFit, SharedString, div, img,
    prelude::*, px,
};
use sid_harness::{
    milestones::State,
    mission::{
        How, Intent,
        board::{Standing, Step},
    },
};

use super::{
    chat::standing,
    parts::{button, link},
};
use crate::{AgentHome, assets::sf_icon, home::Shown, theme::SfTheme};

/// `open`: the card shows all of the mission. `spoken`: the conversation shows this mission, and the composer
/// speaks to it.
pub(super) fn render(
    home: &AgentHome,
    mission: &Shown,
    open: bool,
    spoken: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let key = mission.key;
    let card = &mission.card;
    let live = card.standing.is_live();
    // A mission that waits on the person may have no run going on: a question left open by a run that ended.
    let running = card.can_stop;
    let ring = if spoken {
        theme.acc
    } else if home.hover_card == Some(key) {
        theme.accm
    } else {
        theme.hair
    };
    let trail_open = home.trail == Some(key);
    div()
        .id(("fa-mission", key))
        .flex_none()
        .flex()
        .flex_col()
        .rounded(px(18.))
        .bg(theme.card)
        .shadow(theme.card_shadow(ring))
        .overflow_hidden()
        .on_hover(cx.listener(move |home, hovered: &bool, _, cx| {
            home.hover_card(key, *hovered, cx);
        }))
        .child(head(mission, running, theme, cx))
        .when(live, |body| body.child(progress(mission, theme)))
        .when(live && open, |body| body.child(tab(mission, theme, cx)))
        .when(!live, |body| body.children(ending(mission, open, theme)))
        .when(open && trail_open && !card.trail.is_empty(), |body| {
            body.child(trail(&card.trail, theme))
        })
        .when(open, |body| {
            body.child(foot(mission, trail_open, theme, cx))
        })
}

/// The card's head: what the mission is and how it stands. A click picks it: the conversation shows it. A mission
/// with no run going on can be taken off the list.
fn head(
    mission: &Shown,
    running: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let key = mission.key;
    let live = mission.card.standing.is_live();
    div()
        .id(("fa-mission-head", key))
        .named(move || format!("fa-mission-head-{key}"))
        .px(px(14.))
        .pt(px(14.))
        .pb(px(10.))
        .flex()
        .items_start()
        .gap(px(12.))
        .cursor_pointer()
        .on_click(cx.listener(move |home, _, _, cx| home.pick(key, cx)))
        .child(
            div()
                .flex_none()
                .size(px(32.))
                .rounded(px(11.))
                .flex()
                .items_center()
                .justify_center()
                .bg(if live { theme.accs } else { theme.raise })
                .child(sf_icon(
                    if mission.card.talk { "sid" } else { "browser" },
                    17.,
                    if live { theme.act } else { theme.ink2 },
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_clamp(2)
                        .child(SharedString::from(mission.snapshot.title.clone())),
                )
                .child(div().text_size(px(12.5)).text_color(theme.ink3).child(
                    if mission.card.talk {
                        "Conversation"
                    } else {
                        "Browser mission"
                    },
                )),
        )
        .child(standing(mission.card.standing, theme).mt(px(1.)))
        .when(!running, |head| {
            head.child(
                div()
                    .id(("fa-dismiss", key))
                    .named(move || format!("fa-dismiss-{key}"))
                    .flex_none()
                    .size(px(22.))
                    .rounded(px(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |style| style.bg(theme.raise))
                    .child(sf_icon("x", 14., theme.ink3))
                    .on_click(cx.listener(move |home, _, _, cx| {
                        cx.stop_propagation();
                        home.dismiss(key, cx);
                    })),
            )
        })
}

/// The stages of the plan, when the run wrote one, and the step it is at.
fn progress(mission: &Shown, theme: SfTheme) -> Div {
    let card = &mission.card;
    let done = card
        .stages
        .iter()
        .filter(|stage| stage.state == State::Done)
        .count();
    let step = match card.standing {
        Standing::Taken => "Sid waits until you give the tab back".to_owned(),
        Standing::NeedsYou => "Waiting for you in the conversation".to_owned(),
        _ if card.step.is_empty() => "Getting started".to_owned(),
        _ => card.step.clone(),
    };
    div()
        .px(px(14.))
        .pb(px(12.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .when(!card.stages.is_empty(), |progress| {
            progress.child(
                div()
                    .flex()
                    .gap(px(4.))
                    .children(card.stages.iter().map(|stage| {
                        div()
                            .flex_1()
                            .h(px(4.))
                            .rounded_full()
                            .bg(match stage.state {
                                State::Done => theme.acc,
                                State::Now => theme.accm,
                                State::Failed => theme.warn,
                                State::Waiting => theme.hair2,
                            })
                    })),
            )
        })
        .child(
            div()
                .flex()
                .items_baseline()
                .gap(px(8.))
                .text_size(px(13.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .line_clamp(2)
                        .text_color(theme.ink2)
                        .child(SharedString::from(step)),
                )
                .when(!card.stages.is_empty(), |line| {
                    line.child(
                        div()
                            .flex_none()
                            .text_size(px(12.5))
                            .text_color(theme.ink3)
                            .child(SharedString::from(format!(
                                "{} of {}",
                                (done + 1).min(card.stages.len()),
                                card.stages.len()
                            ))),
                    )
                }),
        )
}

/// The mission's tab as its run last saw it, and the person's part in the run: take the tab over while the run
/// works, give it back, continue after acting on the page, go to the tab, stop the run. What is offered is what the
/// harness says may be done now.
fn tab(mission: &Shown, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let key = mission.key;
    let card = &mission.card;
    let taken = card.standing == Standing::Taken;
    const WIDTH: f32 = super::RIGHT - 24.0 - 28.0;
    div()
        .px(px(14.))
        .pb(px(12.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .children(mission.preview.clone().map(|picture| {
            div()
                .w(px(WIDTH))
                .h(px(WIDTH * 0.625))
                .rounded(px(12.))
                .overflow_hidden()
                .border_1()
                .border_color(if taken { theme.warn } else { theme.hair })
                .child(
                    img(picture)
                        .w(px(WIDTH))
                        .h(px(WIDTH * 0.625))
                        .object_fit(ObjectFit::Contain),
                )
        }))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .when(card.can_take_over, |row| {
                    row.child(button(
                        SharedString::from(format!("fa-take-{key}")),
                        "Take over",
                        false,
                        theme,
                        cx.listener(move |home, _, _, cx| home.intend(key, Intent::TakeOver, cx)),
                    ))
                })
                .when(taken, |row| {
                    row.child(button(
                        SharedString::from(format!("fa-give-{key}")),
                        "Give back to Sid",
                        true,
                        theme,
                        cx.listener(move |home, _, _, cx| home.intend(key, Intent::GiveBack, cx)),
                    ))
                })
                .when(card.can_continue, |row| {
                    row.child(button(
                        SharedString::from(format!("fa-go-on-{key}")),
                        "Continue",
                        true,
                        theme,
                        cx.listener(move |home, _, _, cx| home.intend(key, Intent::Continue, cx)),
                    ))
                })
                .child(button(
                    SharedString::from(format!("fa-tab-{key}")),
                    "Open tab",
                    false,
                    theme,
                    cx.listener(move |home, _, _, cx| home.open_tab(key, cx)),
                ))
                .child(div().flex_1())
                .when(card.can_stop, |row| {
                    row.child(button(
                        SharedString::from(format!("fa-stop-{key}")),
                        "Stop",
                        false,
                        theme,
                        cx.listener(move |home, _, _, cx| home.intend(key, Intent::Stop, cx)),
                    ))
                }),
        )
}

/// The last words of a mission that ended, under how it ended: a few lines of them, more on the open card.
fn ending(mission: &Shown, open: bool, theme: SfTheme) -> Option<Div> {
    let ended = mission.snapshot.ended.as_ref()?;
    let (title, bg, ink) = match ended.how {
        How::Done if mission.card.talk => ("Answer", theme.ok_soft, theme.ok),
        How::Done => ("Result", theme.ok_soft, theme.ok),
        How::Failed => ("Could not finish", theme.raise, theme.ink2),
        How::Stopped => ("Stopped", theme.raise, theme.ink2),
    };
    Some(
        div()
            .mx(px(12.))
            .mb(px(12.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(12.))
            .bg(bg)
            .flex()
            .flex_col()
            .gap(px(2.))
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ink)
                    .child(title),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .line_clamp(if open { 8 } else { 3 })
                    .child(SharedString::from(ended.text.clone())),
            ),
    )
}

/// The lines of the run's work, each with what was used at it.
fn trail(steps: &[Step], theme: SfTheme) -> Div {
    let last = steps.len().saturating_sub(1);
    div()
        .px(px(14.))
        .pb(px(10.))
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(steps.iter().enumerate().map(|(at, step)| {
            let chips: Vec<AnyElement> = step
                .used
                .iter()
                .map(|used| {
                    div()
                        .px(px(9.))
                        .py(px(1.))
                        .rounded_full()
                        .border_1()
                        .border_color(theme.hair2)
                        .text_size(px(12.))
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
                .child(
                    div()
                        .flex_none()
                        .size(px(9.))
                        .mt(px(5.))
                        .rounded_full()
                        .border(px(2.))
                        .border_color(theme.acc)
                        .when(!(step.now && at == last), |dot| dot.bg(theme.acc)),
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

/// The foot of the open card: its trail, and for a mission that ended, its tab and running it again.
fn foot(mission: &Shown, trail_open: bool, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let key = mission.key;
    let live = mission.card.standing.is_live();
    let again = match mission.card.standing {
        Standing::Failed | Standing::Stopped => "Try again",
        _ => "Run again",
    };
    div()
        .px(px(14.))
        .pb(px(12.))
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(14.))
        .gap_y(px(4.))
        .when(!mission.card.trail.is_empty(), |foot| {
            foot.child(link(
                SharedString::from(format!("fa-trail-{key}")),
                if trail_open {
                    "Hide the trail"
                } else {
                    "Show the trail"
                },
                theme,
                cx.listener(move |home, _, _, cx| home.toggle_trail(key, cx)),
            ))
        })
        .when(!live && !mission.card.talk, |foot| {
            foot.child(link(
                SharedString::from(format!("fa-ended-tab-{key}")),
                "Open tab",
                theme,
                cx.listener(move |home, _, _, cx| home.open_tab(key, cx)),
            ))
        })
        .child(div().flex_1())
        .when(!live && mission.request().is_some(), |foot| {
            foot.child(button(
                SharedString::from(format!("fa-again-{key}")),
                again,
                false,
                theme,
                cx.listener(move |home, _, _, cx| home.run_again(key, cx)),
            ))
        })
}
