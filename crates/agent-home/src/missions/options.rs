use gpui::{Context, FontWeight, IntoElement, ObjectFit, div, prelude::*, px};

use crate::{
    AgentHome,
    assets::{card_img, sf_icon},
    model::{Mission, MissionOption, MissionStatus},
    theme::SfTheme,
};

pub(super) fn card(
    mission: &Mission,
    index: usize,
    option: &MissionOption,
    stacked: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let id = mission.id;
    let selected = mission.picked == Some(index);
    div()
        .id(("lane-opt", id * 16 + index))
        .flex()
        .flex_1()
        .min_w_0()
        .when(!stacked, |card| card.flex_col())
        .when(stacked, |card| card.items_center())
        .rounded(px(12.))
        .bg(if selected { theme.accs } else { theme.bg2 })
        .border_1()
        .border_color(if selected { theme.acc } else { theme.hair })
        .overflow_hidden()
        .when(mission.status == MissionStatus::NeedsYou, |card| {
            card.cursor_pointer()
                .hover(move |style| style.bg(theme.accs).border_color(theme.acc))
                .active(move |style| style.bg(theme.accm))
                .on_click(
                    cx.listener(move |view, _, _, cx| view.pick_mission_option(id, index, cx)),
                )
        })
        .when_some(option.img, |card, asset| {
            card.child(
                div()
                    .flex_none()
                    .h(px(62.))
                    .when(stacked, |media| media.w(px(78.)))
                    .when(!stacked, |media| media.w_full())
                    .overflow_hidden()
                    .child(card_img(asset).size_full().object_fit(ObjectFit::Cover)),
            )
        })
        .child(detail(option, theme))
}

fn detail(option: &MissionOption, theme: SfTheme) -> impl IntoElement {
    let value = option.big.as_ref().filter(|value| {
        option.big_sub.is_some()
            || value.starts_with(['$', '₩'])
            || (value.starts_with(|c: char| c.is_ascii_digit())
                && !option.title.contains(value.as_str()))
    });
    div()
        .flex_1()
        .min_w_0()
        .p(px(8.))
        .flex()
        .flex_col()
        .gap(px(3.))
        .when_some(value, |detail, value| {
            detail.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .gap(px(3.))
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.ink)
                    .child(value.clone())
                    .when_some(option.big_sub.as_ref(), |price, unit| {
                        price.child(
                            div()
                                .text_size(px(10.))
                                .text_color(theme.ink2)
                                .child(unit.clone()),
                        )
                    }),
            )
        })
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(11.5))
                .line_height(px(14.))
                .text_color(theme.ink)
                .child(option.title.clone()),
        )
        .child(
            div()
                .text_size(px(10.5))
                .line_height(px(13.))
                .text_color(theme.ink2)
                .child(option.sub.clone()),
        )
        .when(option.best, |detail| {
            detail.child(
                div()
                    .pt(px(3.))
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .text_size(px(9.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.acc)
                    .child(sf_icon("spark", 10., theme.acc))
                    .child("Best match"),
            )
        })
}
