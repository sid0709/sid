use super::*;

pub(super) fn render_message(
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
            prompt,
            why,
            cards,
            selected,
            active,
            ..
        } if !cards.is_empty() => {
            let card = super::choice::question(
                home,
                msg.id,
                prompt,
                why,
                cards,
                (*active, selected.as_deref()),
                theme,
                cx,
            );
            sid_row(theme, enter_t, sid_bubble(theme).child(card)).into_any_element()
        }

        ChatKind::Question {
            num,
            prompt,
            choices,
            selected,
            active,
            ..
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
