use super::*;

pub(super) fn render_lane(
    home: &AgentHome,
    m: &Mission,
    width: f32,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let now_ms = home.now_ms();
    let calm = home.prefs.calm;
    let stacked = width < 295.;
    let mid = m.id;
    let flash = m.flash_until_ms > now_ms;
    let enter_t = if calm || m.born_ms < 0.0 {
        1.0
    } else {
        (((now_ms - m.born_ms) / 500.0) as f32).clamp(0.0, 1.0)
    };
    let rects = home.rects.clone();
    let linked_nodes = m.nodes.clone();

    // Animated left status rail
    let rail = div()
        .absolute()
        .left(px(4.))
        .top(px(12.))
        .bottom(px(12.))
        .w(px(2.))
        .rounded_full();
    let rail = match m.status {
        MissionStatus::Running => {
            let phase = if calm {
                0.5
            } else {
                ((now_ms % 2000.0) / 2000.0) as f32
            };
            let top_stop = (phase * 0.7).clamp(0.0, 0.7);
            rail.bg(linear_gradient(
                180.0,
                linear_color_stop(theme.acc_alpha(0.25 + 0.75 * (1.0 - top_stop)), 0.0),
                linear_color_stop(theme.acc_alpha(0.25 + 0.75 * top_stop), 1.0),
            ))
        }
        MissionStatus::NeedsYou => rail.bg(theme.acc),
        MissionStatus::Done => rail.bg(theme.ok),
        MissionStatus::Stopped => rail.bg(theme.brd),
    };

    // Status badge pill
    let status_pill = match m.status {
        MissionStatus::Running => div()
            .flex_none()
            .px(px(8.0))
            .py(px(3.0))
            .rounded(px(10.0))
            .bg(theme.accs)
            .text_color(theme.acc)
            .text_size(px(10.5))
            .font_weight(FontWeight::SEMIBOLD)
            .flex()
            .items_center()
            .gap(px(5.0))
            .child(sf_icon_w("spark", 11.0, "2.0", theme.acc))
            .child("Running"),
        MissionStatus::NeedsYou => {
            let halo = if calm {
                0.0
            } else {
                let p = ((now_ms % 2000.0) / 2000.0) as f32;
                5.0 * (0.5 - 0.5 * (p * std::f32::consts::TAU).cos())
            };
            div()
                .flex_none()
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(10.0))
                .bg(theme.acc)
                .text_color(hex_rgb(0xffffff))
                .text_size(px(10.5))
                .font_weight(FontWeight::SEMIBOLD)
                .shadow(vec![BoxShadow {
                    color: theme.accs.into(),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(halo),
                }])
                .child("Needs you")
        }
        MissionStatus::Stopped => div()
            .flex_none()
            .px(px(8.0))
            .py(px(3.0))
            .rounded(px(10.0))
            .bg(theme.hair)
            .text_color(theme.ink2)
            .text_size(px(10.5))
            .font_weight(FontWeight::SEMIBOLD)
            .child("Stopped"),
        MissionStatus::Done => div()
            .flex_none()
            .px(px(8.0))
            .py(px(3.0))
            .rounded(px(10.0))
            .bg(rgba_f(23, 166, 115, 0.12))
            .text_color(theme.ok)
            .text_size(px(10.5))
            .font_weight(FontWeight::SEMIBOLD)
            .flex()
            .items_center()
            .gap(px(5.0))
            .child(sf_icon_w("check", 11.0, "2.4", theme.ok))
            .child("Done"),
    };

    let (inline_status, stacked_status) = if stacked {
        (None, Some(status_pill))
    } else {
        (Some(status_pill), None)
    };
    let mut lane = div()
        .id(("mission-lane", mid))
        .relative()
        .flex_none()
        .w_full()
        .rounded(px(18.0))
        .bg(theme.glass2)
        .border_1()
        .border_color(if flash { theme.acc } else { theme.brd })
        .shadow(theme.lane_shadow(flash))
        .overflow_hidden()
        .opacity(enter_t)
        .on_hover(cx.listener(move |view, hovered, _, _| {
            if *hovered {
                for &nid in &linked_nodes {
                    view.mark_node_hot(crate::model::NodeId::Demo(nid), 450.0);
                }
            }
        }))
        .child(
            canvas(
                move |bounds, _, _| {
                    rects.borrow_mut().mission_lanes.insert(mid, bounds);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
        .child(rail)
        // Lane header (clickable to expand/collapse thinking trail)
        .child(
            div()
                .id(("lane-hd", mid))
                .pl(px(16.0))
                .pr(px(14.0))
                .pt(px(12.0))
                .pb(px(8.0))
                .flex()
                .items_start()
                .gap(px(10.0))
                .cursor_pointer()
                .hover(move |header| header.bg(theme.acc_alpha(0.035)))
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.toggle_mission_open(mid, cx);
                }))
                .child(
                    div()
                        .size(px(30.0))
                        .flex_none()
                        .rounded(px(10.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(if m.status != MissionStatus::Done {
                            theme.accs
                        } else {
                            theme.glass2
                        })
                        .when(m.status == MissionStatus::Done, |t| {
                            t.border_1().border_color(theme.hair)
                        })
                        .child(sf_icon(
                            m.icon,
                            15.0,
                            if m.status != MissionStatus::Done {
                                theme.acc
                            } else {
                                theme.ink2
                            },
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_size(px(13.0))
                                .text_color(theme.ink)
                                .line_height(px(17.0))
                                .child(SharedString::from(m.title.clone())),
                        )
                        .child(
                            div()
                                .mt(px(1.0))
                                .text_size(px(11.5))
                                .text_color(theme.ink3)
                                .line_height(px(15.0))
                                .child(SharedString::from(m.sub.clone())),
                        )
                        .children(stacked_status.map(|pill| div().mt(px(6.)).flex().child(pill))),
                )
                .children(inline_status.map(|pill| pill.mt(px(2.))))
                .child(
                    sf_icon("chev", 14.0, theme.ink3).with_transformation(if m.open {
                        Transformation::rotate(radians(std::f32::consts::PI))
                    } else {
                        Transformation::default()
                    }),
                ),
        );

    // Running state: active step + glowing progress bar
    if m.status == MissionStatus::Running
        && let Some(step) = m.active_steps().get(m.step_index)
    {
        let total = m.active_steps().len();
        let pct = m.progress();
        lane = lane
            .child(
                div()
                    .px(px(16.0))
                    .pb(px(10.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .text_color(theme.ink2)
                    .child(spinner(12.0, now_ms, calm, theme))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .line_height(px(16.0))
                            .child(SharedString::from(step.text.clone())),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.0))
                            .text_color(theme.ink3)
                            .child(SharedString::from(format!("{}/{total}", m.step_index + 1))),
                    ),
            )
            .child(
                div()
                    .mx(px(16.0))
                    .mb(px(12.0))
                    .h(px(2.5))
                    .rounded(px(2.0))
                    .bg(theme.hair)
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(gpui::relative(pct))
                            .rounded(px(2.0))
                            .bg(theme.acc)
                            .shadow(vec![BoxShadow {
                                color: theme.acc_alpha(0.6).into(),
                                offset: point(px(0.), px(0.)),
                                blur_radius: px(6.),
                                spread_radius: px(0.),
                            }]),
                    ),
            );
    }

    // The live mission's tab as its run last saw it.
    if let Some(preview) = super::preview::render_preview(m, width, theme, cx) {
        lane = lane.child(preview);
    }

    // Needs you prompt row
    if m.status == MissionStatus::NeedsYou
        && let Some(opts) = &m.options
    {
        lane = lane.child(
            div()
                .px(px(16.0))
                .pb(px(10.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.acc)
                .child(sf_icon("spark", 13.0, theme.acc))
                .child(SharedString::from(format!(
                    "{} options — pick one to finish",
                    opts.len()
                ))),
        );
    }

    // 3-column option cards when NeedsYou or actively running post after pick
    if (m.status == MissionStatus::NeedsYou
        || (m.picked.is_some() && m.status != MissionStatus::Done))
        && let Some(opts) = &m.options
    {
        lane = lane.child(
            div()
                .pl(px(14.0))
                .pr(px(12.0))
                .pb(px(12.0))
                .flex()
                .when(stacked, |row| row.flex_col())
                .gap(px(7.0))
                .children(
                    opts.iter()
                        .enumerate()
                        .map(|(oi, opt)| options::card(m, oi, opt, stacked, theme, cx)),
                ),
        );
    }

    // Done result banner
    if m.status == MissionStatus::Done
        && let Some(res) = &m.result_text
    {
        lane = lane.child(
            div()
                .ml(px(14.0))
                .mr(px(12.0))
                .mb(px(12.0))
                .px(px(12.0))
                .py(px(10.0))
                .rounded(px(13.0))
                .bg(theme.ok_soft)
                .border_1()
                .border_color(theme.ok_brd)
                .text_size(px(12.0))
                .line_height(px(18.0))
                .text_color(theme.ink)
                .child(
                    div()
                        .mb(px(3.0))
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme.ok)
                        .child(sf_icon_w("check", 12.0, "2.4", theme.ok))
                        .child("RESULT"),
                )
                .child(SharedString::from(res.clone())),
        );
    }

    // Expandable thinking trail
    if m.open {
        lane = lane.child(render_trail(m, now_ms, calm, theme));
    }

    lane
}
