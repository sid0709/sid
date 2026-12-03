use gpui::{
    BoxShadow, Context, Div, FontWeight, IntoElement, SharedString, canvas, div,
    linear_color_stop, linear_gradient, point, prelude::*, px,
};

use crate::{
    AgentHome,
    assets::sf_icon,
    logic::format_clock,
    model::TodayItem,
    theme::{SfTheme, hex_rgb, rgba_f},
};

const H8: f64 = 8.0 * 60.0;
const H22: f64 = 22.0 * 60.0;

fn timeline_frac(min: f64) -> f32 {
    (((min - H8) / (H22 - H8)).clamp(0.0, 1.0)) as f32
}

pub(crate) fn render(
    home: &AgentHome,
    col_width: f32,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let now_min = home.now_minutes();
    let now_ms = home.now_ms();
    let rects = home.rects.clone();

    // Order groups: "Just now" always on top, then appearance order
    let mut groups: Vec<&'static str> = Vec::new();
    for item in &home.today_items {
        if !groups.contains(&item.group) {
            groups.push(item.group);
        }
    }
    groups.sort_by_key(|g| if *g == "Just now" { 0 } else { 1 });

    let timeline_w = (col_width - 40.0).max(160.0);

    div()
        .relative()
        .w(px(col_width))
        .h_full()
        .flex_none()
        .min_h_0()
        .flex()
        .flex_col()
        .rounded(px(26.0))
        .bg(theme.glass)
        .border_1()
        .border_color(theme.brd)
        .shadow(theme.panel_shadow())
        .overflow_hidden()
        .child(
            canvas(
                move |bounds, _, _| {
                    rects.borrow_mut().today_col = Some(bounds);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
        // Column header
        .child(
            div()
                .flex_none()
                .px(px(20.0))
                .pt(px(18.0))
                .pb(px(10.0))
                .flex()
                .items_baseline()
                .gap(px(8.0))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(15.0))
                        .text_color(theme.ink)
                        .child("Today"),
                )
                .child(
                    div()
                        .text_size(px(12.0))
                        .text_color(theme.ink3)
                        .child(SharedString::from(home.today_date.clone())),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(20.0))
                        .bg(theme.hair)
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink2)
                        .child(SharedString::from(format_clock(now_min))),
                ),
        )
        // Day timeline bar
        .child(render_timeline(now_min, timeline_w, theme))
        // Scrollable grouped item list
        .child(
            div()
                .id("sf-today-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(12.0))
                .pt(px(4.0))
                .pb(px(16.0))
                .flex()
                .flex_col()
                .children(groups.into_iter().map(|group| {
                    let group_items: Vec<&TodayItem> = home
                        .today_items
                        .iter()
                        .filter(|i| i.group == group)
                        .collect();
                    div()
                        .flex()
                        .flex_col()
                        .child(group_header(group, now_ms, home.prefs.calm, theme))
                        .children(group_items.into_iter().map(|item| {
                            today_row(home, item, now_min, now_ms, theme, cx)
                        }))
                })),
        )
}

fn render_timeline(now_min: f64, width: f32, theme: SfTheme) -> Div {
    let now_x = timeline_frac(now_min) * width;
    let events: [(f64, &str); 3] = [(630.0, "10:30"), (900.0, "3:00"), (1080.0, "6–8 PM")];

    div()
        .relative()
        .flex_none()
        .mx(px(20.0))
        .mb(px(8.0))
        .h(px(36.0))
        // Full track
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(14.0))
                .h(px(3.0))
                .rounded(px(2.0))
                .bg(theme.hair),
        )
        // Past gradient track
        .child(
            div()
                .absolute()
                .left_0()
                .top(px(14.0))
                .w(px(now_x.max(2.0)))
                .h(px(3.0))
                .rounded(px(2.0))
                .bg(linear_gradient(
                    90.0,
                    linear_color_stop(rgba_f(0, 0, 0, 0.0), 0.0),
                    linear_color_stop(theme.accm, 1.0),
                )),
        )
        // Event markers + labels
        .children(events.into_iter().flat_map(|(m, label)| {
            let x = timeline_frac(m) * width;
            [
                div()
                    .absolute()
                    .left(px((x - 4.5).max(0.0)))
                    .top(px(11.0))
                    .size(px(9.0))
                    .rounded(px(3.0))
                    .bg(theme.glass2)
                    .border(px(1.5))
                    .border_color(theme.ink3)
                    .into_any_element(),
                div()
                    .absolute()
                    .left(px((x - 24.0).clamp(0.0, (width - 48.0).max(0.0))))
                    .top(px(23.0))
                    .w(px(48.0))
                    .flex()
                    .justify_center()
                    .text_size(px(9.5))
                    .text_color(theme.ink3)
                    .child(label)
                    .into_any_element(),
            ]
        }))
        // Current time marker dot
        .child(
            div()
                .absolute()
                .left(px((now_x - 7.5).clamp(0.0, (width - 15.0).max(0.0))))
                .top(px(8.0))
                .size(px(15.0))
                .rounded_full()
                .bg(theme.acc)
                .border(px(3.0))
                .border_color(theme.bg)
                .shadow(vec![BoxShadow {
                    color: theme.accs.into(),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(4.),
                }]),
        )
}

fn group_header(group: &'static str, now_ms: f64, calm: bool, theme: SfTheme) -> Div {
    let pulse_p = if calm {
        0.0
    } else {
        ((now_ms % 2000.0) / 2000.0) as f32
    };
    let ring_spread = if pulse_p < 0.7 {
        (pulse_p / 0.7) * 7.0
    } else {
        0.0
    };
    let ring_alpha = if pulse_p < 0.7 {
        (1.0 - pulse_p / 0.7) * 0.45
    } else {
        0.0
    };

    div()
        .px(px(8.0))
        .pt(px(12.0))
        .pb(px(6.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.ink3)
        .when(group == "Just now", |row| {
            row.child(
                div()
                    .size(px(7.0))
                    .rounded_full()
                    .bg(theme.acc)
                    .shadow(vec![BoxShadow {
                        color: theme.acc_alpha(ring_alpha).into(),
                        offset: point(px(0.), px(0.)),
                        blur_radius: px(0.),
                        spread_radius: px(ring_spread),
                    }]),
            )
        })
        .child(SharedString::from(group.to_uppercase()))
}

fn today_row(
    home: &AgentHome,
    item: &TodayItem,
    now_min: f64,
    now_ms: f64,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let id = item.id;
    let hovered = home.hovered_today == Some(id);
    let age_ms = (now_ms - item.born_ms) as f32;
    let enter_t = if age_ms < 0.0 || age_ms >= 800.0 {
        1.0
    } else {
        (age_ms / 800.0).clamp(0.0, 1.0)
    };
    let highlight_alpha = if age_ms > 0.0 && age_ms < 2400.0 {
        (1.0 - age_ms / 2400.0).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let show_handle = hovered || item.hint || item.on_status.is_some() || item.handed;
    let rects = home.rects.clone();

    let meta_row = if let Some(target_min) = item.countdown_min {
        let mins_left = ((target_min as f64 - now_min).round() as i32).max(1);
        div()
            .mt(px(4.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .text_size(px(11.0))
            .text_color(theme.ink3)
            .child(format!("{} ·", item.meta))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.acc)
                    .child(format!("in {mins_left} min")),
            )
    } else {
        div()
            .mt(px(4.0))
            .text_size(px(11.0))
            .text_color(theme.ink3)
            .child(item.meta)
    };

    let action_btn = if let Some(status) = item.on_status {
        div()
            .flex_none()
            .h(px(28.0))
            .px(px(8.0))
            .rounded(px(14.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.ink3)
            .child(sf_icon("check", 13.0, theme.ink3))
            .child(status)
            .into_any_element()
    } else if item.handed {
        div()
            .flex_none()
            .h(px(28.0))
            .px(px(8.0))
            .rounded(px(14.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.ink3)
            .child(sf_icon("check", 13.0, theme.ink3))
            .child("Handed to Sid")
            .into_any_element()
    } else if show_handle && item.mission.is_some() {
        div()
            .id(SharedString::from(format!("handle-{id}")))
            .flex_none()
            .h(px(28.0))
            .px(px(10.0))
            .rounded(px(14.0))
            .bg(theme.accs)
            .text_color(theme.acc)
            .text_size(px(11.5))
            .font_weight(FontWeight::SEMIBOLD)
            .flex()
            .items_center()
            .gap(px(5.0))
            .cursor_pointer()
            .hover(move |s| s.bg(theme.acc).text_color(hex_rgb(0xffffff)))
            .child(sf_icon("sid", 13.0, theme.acc))
            .child("Let Sid handle")
            .on_click(cx.listener(move |view, _, _, cx| {
                view.hand_off_today(id, cx);
            }))
            .into_any_element()
    } else {
        div().into_any_element()
    };

    div()
        .id(SharedString::from(format!("today-{id}")))
        .relative()
        .flex()
        .items_center()
        .gap(px(11.0))
        .px(px(8.0))
        .py(px(10.0))
        .rounded(px(14.0))
        .bg(if hovered {
            theme.glass2
        } else {
            rgba_f(0, 0, 0, 0.0)
        })
        .opacity(if item.handed { 0.55 } else { enter_t })
        .when(highlight_alpha > 0.01, |row| {
            row.border(px(1.5))
                .border_color(theme.acc_alpha(highlight_alpha))
        })
        .on_hover(cx.listener(move |view, is_hover, _, cx| {
            if *is_hover {
                view.hovered_today = Some(id);
            } else if view.hovered_today == Some(id) {
                view.hovered_today = None;
            }
            cx.notify();
        }))
        .child(
            canvas(
                move |bounds, _, _| {
                    rects.borrow_mut().today_items.insert(id, bounds);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
        // Left icon tile
        .child(
            div()
                .size(px(32.0))
                .flex_none()
                .rounded(px(11.0))
                .flex()
                .items_center()
                .justify_center()
                .bg(if item.accent { theme.accs } else { theme.glass2 })
                .when(!item.accent, |tile| tile.border_1().border_color(theme.hair))
                .child(sf_icon(
                    item.icon,
                    15.0,
                    if item.accent { theme.acc } else { theme.ink2 },
                )),
        )
        // Text body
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
                        .line_height(px(17.0))
                        .text_color(theme.ink)
                        .truncate()
                        .child(item.title),
                )
                .child(
                    div()
                        .mt(px(2.0))
                        .text_size(px(12.0))
                        .line_height(px(16.0))
                        .text_color(theme.ink2)
                        .child(item.sub),
                )
                .child(meta_row),
        )
        .child(action_btn)
}
