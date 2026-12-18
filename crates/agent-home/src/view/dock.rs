//! The missions (docs/full-agent-harness.md §12.4): a row of cards under the page, the newest first, and a card for
//! a new one. Each card holds its mission's tab as its run last saw it, what kind of mission it is, its name, how it
//! stands and the stages of its plan. A click brings the mission forward: the page and the conversation show it. A
//! mission with no run going on can be taken off the row.

use crate::named::Named as _;
use design_tokens::{AGENT_MARK, full, radius, shadow};
use gpui::{
    BoxShadow, Context, Div, FontWeight, IntoElement, ObjectFit, Rgba, SharedString, Window, div,
    img, point, prelude::*, px,
};
use sid_harness::{milestones::State, mission::board::Standing};

use crate::{AgentHome, assets::sf_icon, home::Shown, theme::SfTheme};

pub(super) fn render(
    home: &AgentHome,
    theme: SfTheme,
    _: &Window,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let picked = home.open_key();
    div()
        .id("fa-dock")
        .named(|| "fa-dock".into())
        .flex_none()
        .w_full()
        .h(full::DOCK_HEIGHT)
        .px(px(2.))
        .py(px(6.))
        .flex()
        .gap(px(8.))
        .overflow_x_scroll()
        .children(
            home.missions
                .iter()
                .map(|mission| card(mission, picked == Some(mission.key), theme, cx)),
        )
        .child(new_card(theme, cx))
}

/// How a mission stands, in words, with the step it is at.
pub(super) fn status(mission: &Shown) -> String {
    let card = &mission.card;
    let done = card
        .stages
        .iter()
        .filter(|stage| stage.state == State::Done)
        .count();
    let at = if card.stages.is_empty() {
        String::new()
    } else {
        format!(
            " · step {} of {}",
            (done + 1).min(card.stages.len()),
            card.stages.len()
        )
    };
    match card.standing {
        Standing::Idle => "New".to_owned(),
        Standing::Working => format!("Working{at}"),
        Standing::NeedsYou => "Needs you".to_owned(),
        Standing::Taken => "You’re driving".to_owned(),
        Standing::Done => "Done".to_owned(),
        Standing::Failed => "Could not finish".to_owned(),
        Standing::Stopped => "Stopped".to_owned(),
    }
}

/// The dot that says how a mission stands.
pub(super) fn dot_of(standing: Standing, theme: SfTheme) -> Rgba {
    let t = theme.t;
    match standing {
        Standing::Working => AGENT_MARK[3],
        Standing::NeedsYou | Standing::Taken => t.waiting_dot,
        Standing::Done => t.success_dot,
        Standing::Failed => t.error_dot,
        Standing::Idle | Standing::Stopped => t.primary_disabled,
    }
}

fn card(
    mission: &Shown,
    picked: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let t = theme.t;
    let key = mission.key;
    let card = &mission.card;
    let running = card.can_stop;
    let mut edge = shadow(t.shadow_soft);
    edge.insert(
        0,
        BoxShadow {
            color: if picked { t.ink } else { t.hairline_card }.into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(if picked { 2. } else { 1. }),
        },
    );
    div()
        .id(("fa-mission", key))
        .named(move || format!("fa-mission-head-{key}"))
        .relative()
        .flex_none()
        .w(full::DOCK_CARD_WIDTH)
        .h(full::DOCK_CARD_HEIGHT)
        .p(px(8.))
        .flex()
        .gap(px(10.))
        .rounded(radius::CARD)
        .bg(t.card)
        .shadow(edge)
        .cursor_pointer()
        .hover(move |style| style.bg(t.panel))
        .on_click(cx.listener(move |home, _, _, cx| home.pick(key, cx)))
        .child(picture(mission, theme))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(3.))
                .child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink2)
                        .child(if card.talk { "Conversation" } else { "Mission" }),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .line_height(px(18.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .line_clamp(2)
                        .child(SharedString::from(mission.snapshot.title.clone())),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(theme.ink2)
                        .child(SharedString::from(status(mission))),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(3.))
                        .pt(px(2.))
                        .children(card.stages.iter().map(|stage| {
                            div()
                                .flex_1()
                                .h(px(4.))
                                .rounded(px(2.))
                                .bg(match stage.state {
                                    State::Done => t.success_dot,
                                    State::Now => AGENT_MARK[3],
                                    State::Failed => t.waiting_dot,
                                    State::Waiting => t.hairline_strong,
                                })
                        })),
                ),
        )
        .when(!running, |card| {
            card.child(
                div()
                    .id(("fa-dismiss", key))
                    .named(move || format!("fa-dismiss-{key}"))
                    .absolute()
                    .top(px(6.))
                    .right(px(6.))
                    .size(px(22.))
                    .rounded(px(7.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(move |style| style.bg(t.hover_ghost))
                    .child(sf_icon("x", 13., t.ink_tertiary))
                    .on_click(cx.listener(move |home, _, _, cx| {
                        cx.stop_propagation();
                        home.dismiss(key, cx);
                    })),
            )
        })
}

/// A mission's tab as its run last saw it, with how the mission stands in its corner; a mark where it has none.
fn picture(mission: &Shown, theme: SfTheme) -> Div {
    let t = theme.t;
    div()
        .relative()
        .flex_none()
        .w(full::DOCK_PICTURE_WIDTH)
        .h(full::DOCK_PICTURE_HEIGHT)
        .rounded(px(10.))
        .overflow_hidden()
        .bg(t.tile)
        .child(match mission.preview.clone() {
            Some(picture) => div()
                .size_full()
                .child(img(picture).size_full().object_fit(ObjectFit::Cover)),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(sf_icon(
                    if mission.card.talk { "sid" } else { "browser" },
                    24.,
                    t.ink_icon,
                )),
        })
        .child(
            div()
                .absolute()
                .top(px(6.))
                .left(px(6.))
                .size(px(8.))
                .rounded_full()
                .bg(dot_of(mission.card.standing, theme))
                .border_2()
                .border_color(t.card),
        )
}

/// The card that begins a new mission.
fn new_card(theme: SfTheme, cx: &Context<AgentHome>) -> impl IntoElement {
    let t = theme.t;
    div()
        .id("fa-new-mission")
        .named(|| "fa-new-mission".into())
        .flex_none()
        .w(full::DOCK_NEW_WIDTH)
        .h(full::DOCK_CARD_HEIGHT)
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .rounded(radius::CARD)
        .shadow(vec![BoxShadow {
            color: t.hairline_strong.into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.5),
        }])
        .text_size(px(13.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.ink2)
        .cursor_pointer()
        .hover(move |style| style.bg(t.hover_ghost))
        .child(
            div()
                .size(px(34.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(design_tokens::Fills::of(theme.dark).wash)
                .child(sf_icon("plus", 16., t.ink)),
        )
        .child("New mission")
        .on_click(cx.listener(|home, _, window, cx| home.new_mission(window, cx)))
}
