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
                .child(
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
                        .on_click(cx.listener(|home, _, window, cx| home.toggle_demo(window, cx)))
                        .child(if demo { "Hide demo" } else { "Show demo" }),
                )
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

fn render_message(
    home: &AgentHome,
    msg: &ChatMessage,
    now_ms: f64,
    calm: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let enter_t = if calm {
        1.0
    } else {
        (((now_ms - msg.born_ms) / 360.0) as f32).clamp(0.0, 1.0)
    };

    match &msg.kind {
        ChatKind::User(text) => div()
            .w_full()
            .flex()
            .justify_end()
            .opacity(enter_t)
            .child(
                div()
                    .max_w_4_5()
                    .px(px(14.0))
                    .py(px(9.0))
                    .rounded_tl(px(18.0))
                    .rounded_tr(px(18.0))
                    .rounded_bl(px(18.0))
                    .rounded_br(px(6.0))
                    .bg(theme.acc)
                    .text_color(hex_rgb(0xffffff))
                    .text_size(px(13.0))
                    .line_height(px(18.5))
                    .shadow(vec![theme.acc_glow_shadow(8.0, 20.0, 0.42)])
                    .child(SharedString::from(text.clone())),
            )
            .into_any_element(),

        ChatKind::Picture(image, path) => {
            let address = url::Url::from_file_path(path).ok();
            div()
                .w_full()
                .id(gpui::SharedString::from(path.display().to_string()))
                .child(
                    gpui::img(image.clone())
                        .max_w(px(460.))
                        .w_full()
                        .max_h(px(345.))
                        .object_fit(ObjectFit::Contain),
                )
                .when_some(address, |view, address| {
                    view.cursor_pointer()
                        .on_click(move |_, _, cx| cx.open_url(address.as_str()))
                })
                .into_any_element()
        }
        ChatKind::SidText {
            tag,
            is_order,
            text,
            bold_highlight,
        } => {
            let mut body = div()
                .text_size(px(13.0))
                .line_height(px(19.0))
                .text_color(theme.ink);
            if let Some(hl) = bold_highlight {
                if let Some((before, after)) = text.split_once(hl.as_str()) {
                    body = body
                        .flex()
                        .flex_wrap()
                        .child(SharedString::from(before.to_string()))
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .child(SharedString::from(hl.clone())),
                        )
                        .child(SharedString::from(after.to_string()));
                } else {
                    body = body.child(SharedString::from(text.clone()));
                }
            } else {
                body = body.child(SharedString::from(text.clone()));
            }
            sid_row(
                theme,
                enter_t,
                sid_bubble(theme)
                    .when_some(tag.as_deref(), |b, t| {
                        b.child(bubble_tag(t, *is_order, theme))
                    })
                    .child(body),
            )
            .into_any_element()
        }

        ChatKind::Typing => {
            let t = (now_ms * 0.001) as f32;
            sid_row(
                theme,
                enter_t,
                sid_bubble(theme).child(
                    div()
                        .py(px(4.0))
                        .px(px(2.0))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .children((0..3).map(|i| {
                            let phase = if calm {
                                0.0
                            } else {
                                ((t - i as f32 * 0.15) * TAU).sin().max(0.0)
                            };
                            div()
                                .size(px(6.0))
                                .rounded_full()
                                .bg(theme.ink3)
                                .opacity(1.0 - 0.55 * phase)
                                .mb(px(phase * 4.0))
                        })),
                ),
            )
            .into_any_element()
        }

        ChatKind::Analyze { header, done, rows } => {
            let scan_frac = if *done || calm {
                None
            } else {
                Some(((now_ms % 1300.0) / 1300.0) as f32)
            };
            let card = div()
                .relative()
                .w(px(340.0))
                .max_w_full()
                .px(px(14.0))
                .py(px(11.0))
                .rounded_tl(px(6.0))
                .rounded_tr(px(18.0))
                .rounded_bl(px(18.0))
                .rounded_br(px(18.0))
                .bg(theme.glass2)
                .border_1()
                .border_color(theme.brd)
                .overflow_hidden()
                // Shimmering top scan bar while analyzing
                .when_some(scan_frac, |c, p| {
                    let left = -140.0 + p * 480.0;
                    c.child(
                        div()
                            .absolute()
                            .top_0()
                            .left(px(left))
                            .w(px(140.0))
                            .h(px(2.0))
                            .bg(linear_gradient(
                                90.0,
                                linear_color_stop(rgba_f(0, 0, 0, 0.0), 0.0),
                                linear_color_stop(theme.acc, 0.5),
                            )),
                    )
                })
                // Header row with spinner or done dot
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child(if *done {
                            div()
                                .size(px(14.0))
                                .flex_none()
                                .rounded_full()
                                .bg(theme.acc)
                                .into_any_element()
                        } else {
                            spinner(14.0, now_ms, calm, theme).into_any_element()
                        })
                        .child(SharedString::from(header.clone())),
                )
                // Extracted rows
                .when(!rows.is_empty(), |c| {
                    c.child(div().mt(px(8.0)).flex().flex_col().gap(px(5.0)).children(
                        rows.iter().map(|r| {
                            let val_el = match &r.value {
                                AnalyzeValue::Plain(s) => div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(theme.ink)
                                    .child(SharedString::from(s.clone()))
                                    .into_any_element(),
                                AnalyzeValue::BoldLead { bold, rest } => div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_wrap()
                                    .text_color(theme.ink)
                                    .child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .child(SharedString::from(bold.clone())),
                                    )
                                    .child(SharedString::from(rest.clone()))
                                    .into_any_element(),
                                AnalyzeValue::Memories(items) => div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_wrap()
                                    .gap(px(4.0))
                                    .children(items.iter().map(|&(_, label)| {
                                        div()
                                            .px(px(7.0))
                                            .py(px(1.5))
                                            .rounded(px(9.0))
                                            .bg(theme.accs)
                                            .text_color(theme.acc)
                                            .text_size(px(11.0))
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(label)
                                    }))
                                    .into_any_element(),
                            };
                            div()
                                .flex()
                                .items_start()
                                .gap(px(8.0))
                                .text_size(px(12.0))
                                .child(
                                    div()
                                        .w(px(64.0))
                                        .flex_none()
                                        .pt(px(1.0))
                                        .text_size(px(10.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(theme.ink3)
                                        .child(SharedString::from(r.key.to_uppercase())),
                                )
                                .child(val_el)
                        }),
                    ))
                });
            sid_row(theme, enter_t, card).into_any_element()
        }

        ChatKind::Question {
            num,
            prompt,
            choices,
            selected,
            active,
        } => {
            let used = selected.is_some() || !*active;
            let msg_id = msg.id;
            let bubble = sid_bubble(theme)
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(6.0))
                        .child(
                            div()
                                .text_size(px(10.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink3)
                                .child(*num),
                        )
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(theme.ink)
                                .child(SharedString::from(prompt.clone())),
                        ),
                )
                .child(div().mt(px(8.0)).flex().flex_wrap().gap(px(6.0)).children(
                    choices.iter().enumerate().map(|(ci, choice)| {
                        let is_sel = selected.as_deref() == Some(choice.as_str());
                        let choice_val = choice.clone();
                        div()
                            .id(gpui::SharedString::from(format!("q-chip-{msg_id}-{ci}")))
                            .h(px(30.0))
                            .px(px(12.0))
                            .rounded(px(15.0))
                            .border_1()
                            .border_color(if is_sel { theme.acc } else { theme.accm })
                            .bg(if is_sel { theme.acc } else { theme.glass2 })
                            .text_color(if is_sel { hex_rgb(0xffffff) } else { theme.acc })
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex()
                            .items_center()
                            .opacity(if used && !is_sel { 0.35 } else { 1.0 })
                            .when(!used, |btn| {
                                btn.cursor_pointer()
                                    .hover(move |s| {
                                        s.bg(theme.acc)
                                            .border_color(theme.acc)
                                            .text_color(hex_rgb(0xffffff))
                                    })
                                    .on_click(cx.listener(move |view, _, window, cx| {
                                        view.answer_question(
                                            msg_id,
                                            choice_val.clone(),
                                            window,
                                            cx,
                                        );
                                    }))
                            })
                            .child(SharedString::from(choice.clone()))
                    }),
                ));
            sid_row(theme, enter_t, bubble).into_any_element()
        }

        ChatKind::OptionsPrompt {
            mission_id,
            mission_title,
            option_labels,
            selected,
        } => {
            let mission_id = *mission_id;
            let picked = (*selected).or_else(|| {
                home.missions
                    .iter()
                    .find(|m| m.id == mission_id)
                    .and_then(|m| m.picked)
            });
            let used = picked.is_some();
            let msg_id = msg.id;

            let bubble = sid_bubble(theme)
                .child(bubble_tag("Options", true, theme))
                .child(
                    div()
                        .text_size(px(13.0))
                        .line_height(px(19.0))
                        .text_color(theme.ink)
                        .child(SharedString::from(format!(
                            "{} options ready for {} — pick one on the right.",
                            option_labels.len(),
                            mission_title
                        ))),
                )
                .child(div().mt(px(8.0)).flex().flex_wrap().gap(px(6.0)).children(
                    option_labels.iter().enumerate().map(|(oi, label)| {
                        let is_sel = picked == Some(oi);
                        div()
                            .id(("opt-chip", msg_id * 16 + oi))
                            .h(px(30.0))
                            .px(px(12.0))
                            .rounded(px(15.0))
                            .border_1()
                            .border_color(if is_sel { theme.acc } else { theme.accm })
                            .bg(if is_sel { theme.acc } else { theme.glass2 })
                            .text_color(if is_sel { hex_rgb(0xffffff) } else { theme.acc })
                            .text_size(px(12.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex()
                            .items_center()
                            .opacity(if used && !is_sel { 0.35 } else { 1.0 })
                            .when(!used, |btn| {
                                btn.cursor_pointer()
                                    .hover(move |s| {
                                        s.bg(theme.acc)
                                            .border_color(theme.acc)
                                            .text_color(hex_rgb(0xffffff))
                                    })
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.pick_mission_option(mission_id, oi, cx);
                                    }))
                            })
                            .child(SharedString::from(label.clone()))
                    }),
                ));
            sid_row(theme, enter_t, bubble).into_any_element()
        }

        ChatKind::MissionCard {
            mission_id,
            icon,
            title,
            sub,
            others_count,
        } => {
            let mission_id = *mission_id;
            let pct = home
                .missions
                .iter()
                .find(|m| m.id == mission_id)
                .map(|m| m.chat_progress())
                .unwrap_or(1.0);
            let card = sid_bubble(theme)
                .child(bubble_tag("Mission started", true, theme))
                .child(
                    div()
                        .id(("chat-ms", mission_id))
                        .w(px(320.0))
                        .max_w_full()
                        .px(px(14.0))
                        .py(px(11.0))
                        .rounded(px(16.0))
                        .border_1()
                        .border_color(theme.accm)
                        .bg(linear_gradient(
                            135.0,
                            linear_color_stop(theme.accs, 0.0),
                            linear_color_stop(rgba_f(0, 0, 0, 0.0), 1.0),
                        ))
                        .cursor_pointer()
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.focus_mission(mission_id, cx);
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(12.5))
                                .text_color(theme.ink)
                                .child(sf_icon(icon, 15.0, theme.acc))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .child(SharedString::from(title.clone())),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .flex()
                                        .items_center()
                                        .gap(px(2.0))
                                        .text_size(px(11.0))
                                        .text_color(theme.acc)
                                        .child("View")
                                        .child(sf_icon("arrow", 12.0, theme.acc)),
                                ),
                        )
                        .child(
                            div()
                                .mt(px(3.0))
                                .text_size(px(11.5))
                                .text_color(theme.ink2)
                                .child(SharedString::from(format!(
                                    "{sub} · running alongside {others_count} others"
                                ))),
                        )
                        .child(
                            div()
                                .mt(px(9.0))
                                .h(px(3.0))
                                .w_full()
                                .rounded(px(2.0))
                                .bg(theme.hair)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(gpui::relative(pct))
                                        .rounded(px(2.0))
                                        .bg(theme.acc),
                                ),
                        ),
                );
            sid_row(theme, enter_t, card).into_any_element()
        }
    }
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
