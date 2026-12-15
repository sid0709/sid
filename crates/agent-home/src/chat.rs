mod choice;
mod message;

use message::render_message;
use std::f32::consts::TAU;

use gpui::{
    BoxShadow, Context, Div, FontWeight, IntoElement, ObjectFit, PathBuilder, SharedString, canvas,
    div, linear_color_stop, linear_gradient, point, prelude::*, px,
};

use crate::{
    AgentHome,
    assets::{card_img, sf_icon},
    data::SUGGESTIONS,
    model::{AnalyzeValue, ChatKind, ChatMessage},
    theme::{SfTheme, hex_rgb, rgba_f, rgba_hsla},
};

pub(crate) fn render(
    home: &AgentHome,
    center_width: f32,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let now_ms = home.now_ms();
    let calm = home.prefs.calm;
    let demo = home.showing_demo();
    let show_key_pills = center_width >= if demo { 565.0 } else { 480.0 };
    let demo_disabled = home.busy;

    let (demo_bg, demo_fg) = if theme.dark {
        (theme.acc, hex_rgb(0xffffff))
    } else {
        (theme.ink, theme.bg)
    };

    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .rounded(px(26.0))
        .bg(theme.glass)
        .border_1()
        .border_color(theme.brd)
        .shadow(theme.panel_shadow())
        .overflow_hidden()
        // Header
        .child(
            div()
                .flex_none()
                .px(px(20.0))
                .pt(px(18.0))
                .pb(px(10.0))
                .border_b_1()
                .border_color(theme.hair)
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(15.0))
                        .text_color(theme.ink)
                        .child("Sid"),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.ink3)
                        .child("chat or give an order"),
                )
                .child(div().flex_1())
                .when(show_key_pills, |row| {
                    row.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(pill("● Chat", false, theme))
                            .child(pill("● Order → mission", true, theme)),
                    )
                })
                // The demo's missions and memories are samples: it is offered only for demos
                // and screenshots (SID_DEMO=1), and its own view keeps the way back.
                .when(demo || crate::demo_offered(), |row| {
                    row.child(
                        div()
                            .id("sf-toggle-demo")
                            .flex_none()
                            .h(px(28.0))
                            .px(px(12.0))
                            .rounded(px(14.0))
                            .bg(if demo { theme.hair } else { demo_bg })
                            .text_color(if demo { theme.ink2 } else { demo_fg })
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex()
                            .items_center()
                            .cursor_pointer()
                            .on_click(
                                cx.listener(|home, _, window, cx| home.toggle_demo(window, cx)),
                            )
                            .child(if demo { "Hide demo" } else { "Show demo" }),
                    )
                })
                .when(demo, |row| {
                    row.child(
                        div()
                            .id("sf-run-demo")
                            .flex_none()
                            .h(px(28.0))
                            .px(px(12.0))
                            .rounded(px(14.0))
                            .bg(demo_bg)
                            .text_color(demo_fg)
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .opacity(if demo_disabled { 0.4 } else { 1.0 })
                            .when(!demo_disabled, |btn| {
                                btn.cursor_pointer()
                                    .on_click(cx.listener(|view, _, window, cx| {
                                        view.run_demo(window, cx);
                                    }))
                            })
                            .child(sf_icon("play", 12.0, demo_fg))
                            .child("Run demo"),
                    )
                }),
        )
        // Scrollable chat messages
        .child(
            div()
                .id("sf-chat-msgs")
                .track_scroll(&home.chat_scroll)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(16.0))
                .pt(px(14.0))
                .pb(px(8.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .children(
                    home.messages
                        .iter()
                        .map(|msg| render_message(home, msg, now_ms, calm, theme, cx)),
                ),
        )
        // Sample prompts belong to the demo workspace.
        .when(demo, |panel| {
            panel.child(
                div()
                    .flex_none()
                    .px(px(14.0))
                    .pt(px(8.0))
                    .pb(px(14.0))
                    .flex()
                    .flex_wrap()
                    .gap(px(6.0))
                    .children(
                        SUGGESTIONS
                            .iter()
                            .enumerate()
                            .map(|(i, &(kind, label, full))| {
                                div()
                                    .id(("sugg", i))
                                    .h(px(28.0))
                                    .px(px(11.0))
                                    .rounded(px(14.0))
                                    .bg(theme.glass2)
                                    .border_1()
                                    .border_color(theme.hair)
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .text_size(px(11.5))
                                    .text_color(theme.ink2)
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(theme.accs).border_color(theme.accm))
                                    .child(div().text_color(theme.ink3).child(kind))
                                    .child(label)
                                    .on_click(cx.listener(move |view, _, window, cx| {
                                        view.handle_input(full.to_string(), false, window, cx);
                                    }))
                            }),
                    ),
            )
        })
}

fn pill(text: &'static str, accent: bool, theme: SfTheme) -> Div {
    div()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(20.0))
        .bg(if accent { theme.accs } else { theme.hair })
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(if accent { theme.acc } else { theme.ink2 })
        .child(text)
}

fn sid_avatar(theme: SfTheme) -> Div {
    div()
        .size(px(26.0))
        .flex_none()
        .rounded_full()
        .overflow_hidden()
        .bg(hex_rgb(0x8a5a3c))
        .border(px(1.5))
        .border_color(theme.brd)
        .shadow(vec![BoxShadow {
            color: rgba_hsla(0, 0, 0, 0.12),
            offset: point(px(0.), px(2.)),
            blur_radius: px(6.),
            spread_radius: px(0.),
        }])
        .child(card_img("av").size_full().object_fit(ObjectFit::Cover))
}

fn bubble_tag(label: &str, is_order: bool, theme: SfTheme) -> Div {
    let col = if is_order { theme.acc } else { theme.ink3 };
    div()
        .mb(px(4.0))
        .flex()
        .items_center()
        .gap(px(5.0))
        .text_size(px(10.0))
        .font_weight(FontWeight::BOLD)
        .text_color(col)
        .child(div().size(px(6.0)).rounded_full().bg(col))
        .child(SharedString::from(label.to_uppercase()))
}

fn sid_row(theme: SfTheme, opacity: f32, content: Div) -> Div {
    div()
        .w_full()
        .max_w_5_6()
        .flex()
        .items_start()
        .gap(px(9.0))
        .opacity(opacity)
        .child(sid_avatar(theme))
        .child(content)
}

fn sid_bubble(theme: SfTheme) -> Div {
    div()
        .flex_1()
        .min_w_0()
        .px(px(13.0))
        .py(px(9.0))
        .rounded_tl(px(6.0))
        .rounded_tr(px(18.0))
        .rounded_bl(px(18.0))
        .rounded_br(px(18.0))
        .bg(theme.glass2)
        .border_1()
        .border_color(theme.brd)
        .shadow(vec![BoxShadow {
            color: if theme.dark {
                rgba_hsla(0, 0, 0, 0.35)
            } else {
                rgba_hsla(20, 30, 80, 0.10)
            },
            offset: point(px(0.), px(4.)),
            blur_radius: px(14.),
            spread_radius: px(-8.),
        }])
}

/// Crisp 60fps spinning ring indicator used by `.an .sp`, `.lane .sp`, `.step.act .b`.
pub(crate) fn spinner(diam: f32, now_ms: f64, calm: bool, theme: SfTheme) -> impl IntoElement {
    let angle = if calm {
        0.0
    } else {
        ((now_ms % 800.0) / 800.0) as f32 * TAU
    };
    let track = theme.accm;
    let arc = theme.acc;

    div().size(px(diam)).flex_none().child(
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                let cx = (bounds.origin.x + bounds.size.width * 0.5).to_f64() as f32;
                let cy = (bounds.origin.y + bounds.size.height * 0.5).to_f64() as f32;
                let r = diam * 0.5 - 1.5;

                // Track ring
                let mut bg_pb = PathBuilder::stroke(px(2.0));
                for i in 0..=20 {
                    let a = (i as f32 / 20.0) * TAU;
                    let p = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
                    if i == 0 {
                        bg_pb.move_to(p);
                    } else {
                        bg_pb.line_to(p);
                    }
                }
                bg_pb.close();
                if let Ok(path) = bg_pb.build() {
                    window.paint_path(path, track);
                }

                // Active 90-degree spinner arc
                let mut fg_pb = PathBuilder::stroke(px(2.0));
                for i in 0..=10 {
                    let a = angle + (i as f32 / 10.0) * (TAU * 0.28);
                    let p = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
                    if i == 0 {
                        fg_pb.move_to(p);
                    } else {
                        fg_pb.line_to(p);
                    }
                }
                if let Ok(path) = fg_pb.build() {
                    window.paint_path(path, arc);
                }
            },
        )
        .size_full(),
    )
}
