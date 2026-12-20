//! The lines of the rail's day: where now is, and a line of the day with its hour, its mark of what sort it is and the
//! buttons it offers.

use design_tokens::AGENT_MARK;
use gpui::{
    Context, Div, FontWeight, IntoElement, Rgba, SharedString, div, linear_color_stop,
    linear_gradient, prelude::*, px,
};
use sid_harness::mission::agenda::{Item, Kind, Section, Source};
use time::UtcOffset;

use super::{
    lines::{Act, actions},
    meta_of,
};
use crate::{AgentHome, assets::sf_icon_w, theme::SfTheme, view::parts::button, when};

/// The red of the line that says where now is, as the canvas has it.
const NOW: Rgba = Rgba {
    r: 229. / 255.,
    g: 72. / 255.,
    b: 77. / 255.,
    a: 1.,
};

/// Where now is: the hour in red, a dot and a line that fades.
pub(super) fn now_line(now: u64, offset: UtcOffset) -> Div {
    div()
        .flex_none()
        .h(px(22.))
        .pl(px(6.))
        .pr(px(8.))
        .flex()
        .items_center()
        .gap(px(8.))
        .child(
            div()
                .flex_none()
                .w(px(38.))
                .text_right()
                .text_size(px(12.))
                .line_height(px(16.))
                .font_weight(FontWeight::BOLD)
                .text_color(NOW)
                .child(SharedString::from(hour_of(now, offset))),
        )
        .child(
            div().flex_none().w(px(14.)).flex().justify_center().child(
                div()
                    .size(px(9.))
                    .rounded_full()
                    .bg(NOW)
                    .border_2()
                    .border_color(Rgba { a: 0.18, ..NOW }),
            ),
        )
        .child(div().flex_1().h(px(1.5)).bg(linear_gradient(
            90.,
            linear_color_stop(NOW, 0.),
            linear_color_stop(Rgba { a: 0., ..NOW }, 1.),
        )))
}

/// The hour of a moment for the column of hours: "9:30", with no "AM" or "PM".
fn hour_of(at: u64, offset: UtcOffset) -> String {
    when::clock(at, offset)
        .trim_end_matches(" AM")
        .trim_end_matches(" PM")
        .to_owned()
}

/// The mark of a line, in the column the day's thread runs down: a square for an event, a round mark for a
/// scheduled task, a ring for a reminder, a dot for what the agent has to do with.
fn node(item: &Item, theme: SfTheme) -> Div {
    let t = theme.t;
    let slot = div().flex_none().flex().justify_center().pt(px(4.));
    match (&item.kind, &item.section) {
        (Kind::Event { .. }, _) => {
            slot.child(div().size(px(10.)).mt(px(1.)).rounded(px(3.)).bg(t.link))
        }
        (Kind::Task { .. } | Kind::Scheduled, _) => slot.child(
            div()
                .size(px(15.))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(t.memory_wash)
                .child(sf_icon_w("repeat", 9., "2.4", t.memory)),
        ),
        (Kind::Reminder { .. }, _) => slot.child(
            div()
                .size(px(13.))
                .mt(px(1.))
                .rounded_full()
                .border(px(1.5))
                .border_color(t.ink_tertiary),
        ),
        (_, Section::NeedsYou) => slot.child(
            div()
                .size(px(8.))
                .mt(px(1.))
                .rounded_full()
                .bg(t.waiting_dot)
                .border_2()
                .border_color(t.card),
        ),
        _ => slot.child(
            div()
                .size(px(8.))
                .mt(px(1.))
                .rounded_full()
                .bg(AGENT_MARK[3])
                .border_2()
                .border_color(t.card),
        ),
    }
}

pub(super) fn row(
    item: &Item,
    now: u64,
    offset: UtcOffset,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let t = theme.t;
    let key = item.key();
    let waits = item.section == Section::NeedsYou;
    let buttons = actions(item, now, offset);
    let time = match (item.at_ms, waits || item.section == Section::Running) {
        (_, true) => "Now".to_owned(),
        (Some(at), _) => hour_of(at, offset),
        (None, _) => String::new(),
    };
    div()
        .flex_none()
        .w_full()
        .pl(px(6.))
        .pr(px(8.))
        .py(px(5.))
        .flex()
        .gap(px(8.))
        .rounded(px(10.))
        .when(waits, |row| row.bg(t.waiting_wash))
        .child(
            div()
                .flex_none()
                .w(px(38.))
                .pt(px(1.))
                .text_right()
                .text_size(px(12.))
                .line_height(px(18.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.ink2)
                .child(SharedString::from(time)),
        )
        .child(
            div()
                .flex_none()
                .w(px(14.))
                .relative()
                // The thread of the day, behind the marks.
                .child(
                    div()
                        .absolute()
                        .top(px(-5.))
                        .bottom(px(-5.))
                        .left(px(6.5))
                        .w(px(1.))
                        .bg(t.hairline),
                )
                .child(node(item, theme)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .truncate()
                        .text_size(px(14.))
                        .line_height(px(20.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(SharedString::from(item.title.clone())),
                )
                .when(!item.detail.is_empty(), |body| {
                    body.child(
                        div()
                            .text_size(px(12.))
                            .line_height(px(16.))
                            .text_color(theme.ink2)
                            .line_clamp(2)
                            .child(SharedString::from(item.detail.clone())),
                    )
                })
                .child(
                    div()
                        .truncate()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(t.ink_tertiary)
                        .child(SharedString::from(meta_of(item, now, offset))),
                )
                .when(!buttons.is_empty(), |body| {
                    body.child(div().mt(px(6.)).flex().flex_wrap().gap(px(6.)).children(
                        buttons.into_iter().map(|(words, act, primary)| {
                            act_button(&key, &item.source, words, act, primary, theme, cx)
                        }),
                    ))
                }),
        )
}

/// A button of a line: what the line offers, the first being what it is most for.
pub(in crate::view) fn act_button(
    key: &str,
    source: &Source,
    words: &'static str,
    act: Act,
    primary: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let source = source.clone();
    button(
        SharedString::from(format!("fa-today-{key}-{words}")),
        words,
        primary,
        theme,
        cx.listener(move |home, _, window, cx| match &act {
            Act::Do(action) => home.act_on_today(&source, *action, cx),
            Act::Prepare(goal) => home.prepare_for(goal.clone(), window, cx),
        }),
    )
    .h(px(26.))
    .px(px(10.))
    .text_size(px(12.))
}
