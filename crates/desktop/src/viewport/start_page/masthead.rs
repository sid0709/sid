use std::{f32::consts::PI, time::Duration};

use gpui::{
    Animation, AnimationExt as _, App, Div, FontWeight, SharedString, Transformation, div,
    prelude::*, px, radians, rgb, size,
};

use crate::{chrome::shadow, window::BrowserWindow};

use super::StartPalette;

pub(super) fn render(
    browser: &BrowserWindow,
    width: f32,
    height: f32,
    palette: StartPalette,
    cx: &App,
) -> Div {
    let now = browser.clock;
    let hour = now.hour();
    let greeting = match hour {
        5..12 => "Good morning",
        12..18 => "Good afternoon",
        _ => "Good evening",
    };
    let greeting = browser
        .kind
        .source_id()
        .and_then(|id| crate::app::directory(cx).get(id))
        .map_or_else(
            || SharedString::from(greeting),
            |profile| SharedString::from(format!("{greeting}, {}", profile.name)),
        );
    let time = format!(
        "{}:{:02}",
        if hour.is_multiple_of(12) {
            12
        } else {
            hour % 12
        },
        now.minute()
    );
    let date = format!(
        "{} · {} {}",
        &now.weekday().to_string()[..3],
        &now.month().to_string()[..3],
        now.day()
    )
    .to_uppercase();
    let gutter = if width < 480. { 24. } else { 40. };
    div()
        .absolute()
        .top(px((height * 0.06).clamp(20., 64.)))
        .left(px(gutter))
        .right(px(gutter))
        .flex()
        .items_start()
        .justify_between()
        .gap(px(12.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::BOLD)
                .line_height(px(43.))
                .text_size(px((height * 0.038).clamp(24., 38.).min(width * 0.085)))
                .when(browser.profile.start_greeting, |label| {
                    label.child(greeting)
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(6.))
                .flex_none()
                .when(browser.profile.start_clock, |column| {
                    column.child(
                        div()
                            .flex()
                            .items_end()
                            .gap(px(8.))
                            .child(
                                div()
                                    .text_size(px((height * 0.042).clamp(28., 42.)))
                                    .line_height(px((height * 0.042).clamp(28., 42.)))
                                    .font_weight(FontWeight::LIGHT)
                                    .child(SharedString::from(time)),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(rgb(palette.muted))
                                    .pb(px(3.))
                                    .child(if hour < 12 { "AM" } else { "PM" }),
                            ),
                    )
                })
                .when(browser.profile.start_greeting, |column| {
                    column.child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgb(palette.muted))
                            .child(SharedString::from(date)),
                    )
                }),
        )
}

pub(super) fn mark(
    height: f32,
    color: u32,
    window_height: f32,
    spin: usize,
    focused: bool,
    motion: browser_core::StartMotion,
) -> impl IntoElement {
    let width = height * 0.8256;
    div()
        .relative()
        .w(px(width))
        .h(px(height))
        .flex_none()
        .mt(px(if window_height < 600. { 8. } else { 42. }))
        .mb(px(if window_height < 600. { 20. } else { 46. }))
        .when(focused, |mark| {
            mark.child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded_full()
                    .shadow(vec![shadow(0., height * 0.5, (color << 8) | 0x43)]),
            )
        })
        .children(mark_layers(width, height, color, spin, motion))
}

fn mark_layers(
    width: f32,
    height: f32,
    color: u32,
    spin: usize,
    motion: browser_core::StartMotion,
) -> [gpui::AnyElement; 2] {
    use browser_core::StartMotion;

    let motion = if crate::chrome::motion::reduced() {
        StartMotion::Still
    } else {
        motion
    };

    let glow = gpui::svg()
        .path("sid-glow.svg")
        .absolute()
        .left(px(-height * 0.32))
        .top(px(-height * 0.32))
        .w(px(width + height * 0.64))
        .h(px(height * 1.64))
        .text_color(rgb(color));
    let logo = gpui::svg()
        .path("sid-mark")
        .w(px(width))
        .h(px(height))
        .text_color(rgb(color));
    let (duration, rotation) = match motion {
        StartMotion::Cinematic => (900, PI),
        StartMotion::Quick => (280, 0.),
        StartMotion::Still => {
            return [
                glow.opacity(0.42).into_any_element(),
                logo.into_any_element(),
            ];
        }
    };
    let animation =
        || Animation::new(Duration::from_millis(duration)).with_easing(|t| 1. - (1. - t).powi(4));
    [
        glow.with_animation(("start-glow", spin), animation(), |glow, t| {
            glow.opacity(0.42 * t)
        })
        .into_any_element(),
        logo.with_animation(("start-mark", spin), animation(), move |logo, t| {
            logo.opacity(t).with_transformation(
                Transformation::rotate(radians(-rotation * (1. - t)))
                    .with_scaling(size(0.55 + 0.45 * t, 0.55 + 0.45 * t)),
            )
        })
        .into_any_element(),
    ]
}
