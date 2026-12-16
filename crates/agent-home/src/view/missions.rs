//! Missions, the right panel (docs/full-agent-harness.md §12.4): each mission of the window as a card, the newest
//! first. One card is open: the one the conversation shows.

use gpui::{Context, Div, FontWeight, IntoElement, SharedString, div, prelude::*, px};
use sid_harness::mission::board::Standing;

use super::{
    mission_card,
    parts::{button, panel},
};
use crate::{AgentHome, theme::SfTheme};

pub(super) fn render(home: &AgentHome, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let count = |standing: Standing| {
        home.missions
            .iter()
            .filter(|mission| mission.card.standing == standing)
            .count()
    };
    let waits = count(Standing::NeedsYou) + count(Standing::Taken);
    let mut said = Vec::new();
    match count(Standing::Working) {
        0 => {}
        works => said.push(format!("{works} working")),
    }
    match waits {
        0 => {}
        1 => said.push("1 needs you".to_owned()),
        waits => said.push(format!("{waits} need you")),
    }
    // The card of the mission the conversation shows is the one spoken to; it is open, and while the person begins
    // a new mission, the card of the one that most wants them stays open.
    let spoken = home.shown_key();
    let open = spoken.or_else(|| home.lead());
    panel(theme)
        .size_full()
        .child(
            div()
                .flex_none()
                .px(px(20.))
                .pt(px(16.))
                .pb(px(10.))
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .text_size(px(16.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Missions"),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink3)
                        .child(SharedString::from(said.join(", "))),
                )
                .child(button(
                    "fa-new-mission-panel",
                    "New",
                    home.is_fresh(),
                    theme,
                    cx.listener(|home, _, window, cx| home.new_mission(window, cx)),
                )),
        )
        .child(
            div()
                .id("fa-missions")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(12.))
                .pt(px(2.))
                .pb(px(14.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .when(home.missions.is_empty(), |list| {
                    list.child(
                        div()
                            .px(px(8.))
                            .py(px(4.))
                            .text_size(px(13.))
                            .text_color(theme.ink3)
                            .child("No missions yet. Give Sid one in the box below."),
                    )
                })
                .children(home.missions.iter().map(|mission| {
                    let (open, spoken) = (open == Some(mission.key), spoken == Some(mission.key));
                    mission_card::render(home, mission, open, spoken, theme, cx).into_any_element()
                })),
        )
}
