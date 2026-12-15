mod lane;
mod preview;
mod trail;

use lane::render_lane;
use trail::render_trail;
mod options;

use gpui::{
    BoxShadow, Context, Div, FontWeight, IntoElement, SharedString, Transformation, canvas, div,
    linear_color_stop, linear_gradient, point, prelude::*, px, radians,
};

use crate::{
    AgentHome,
    assets::{sf_icon, sf_icon_w},
    chat::spinner,
    data::{MEMORIES, SKILLS},
    model::{Mission, MissionPhase, MissionStatus, StepState},
    theme::{SfTheme, hex_rgb, rgba_f},
};

pub(crate) fn render(
    home: &AgentHome,
    col_width: f32,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let now_ms = home.now_ms();
    let calm = home.prefs.calm;
    let rects = home.rects.clone();

    let r = home
        .missions
        .iter()
        .filter(|m| m.status == MissionStatus::Running)
        .count();
    let n = home
        .missions
        .iter()
        .filter(|m| m.status == MissionStatus::NeedsYou)
        .count();
    let d = home
        .missions
        .iter()
        .filter(|m| m.status == MissionStatus::Done)
        .count();
    let mut count_str = format!("{r} running");
    if n > 0 {
        count_str.push_str(&format!(" · {n} need you"));
    }
    if d > 0 {
        count_str.push_str(&format!(" · {d} done"));
    }

    let dot_pulse = if calm {
        0.0
    } else {
        ((now_ms % 2000.0) / 2000.0) as f32
    };
    let dot_spread = if dot_pulse < 0.7 {
        (dot_pulse / 0.7) * 7.0
    } else {
        0.0
    };
    let dot_alpha = if dot_pulse < 0.7 {
        (1.0 - dot_pulse / 0.7) * 0.45
    } else {
        0.0
    };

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
                    rects.borrow_mut().missions_col = Some(bounds);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
        // Header
        .child(
            div()
                .flex_none()
                .px(px(20.0))
                .pt(px(18.0))
                .pb(px(10.0))
                .flex()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(15.0))
                        .text_color(theme.ink)
                        .child("Missions"),
                )
                .child(div().flex_1())
                .child(
                    div()
                        .size(px(7.0))
                        .rounded_full()
                        .bg(theme.acc)
                        .shadow(vec![BoxShadow {
                            color: theme.acc_alpha(dot_alpha).into(),
                            offset: point(px(0.), px(0.)),
                            blur_radius: px(0.),
                            spread_radius: px(dot_spread),
                        }]),
                )
                .child(
                    div()
                        .px(px(8.0))
                        .py(px(3.0))
                        .rounded(px(20.0))
                        .bg(theme.accs)
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.acc)
                        .child(SharedString::from(count_str)),
                ),
        )
        // Scrollable mission lanes
        .child(
            div()
                .id("sf-missions-scroll")
                .track_scroll(&home.missions_scroll)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(12.0))
                .pt(px(4.0))
                .pb(px(16.0))
                .flex()
                .flex_col()
                .gap(px(10.0))
                .when(home.missions.is_empty(), |list| {
                    list.child(
                        div()
                            .px(px(8.))
                            .py(px(10.))
                            .text_color(theme.ink3)
                            .child("No missions yet."),
                    )
                })
                .children(
                    home.missions
                        .iter()
                        .map(|m| render_lane(home, m, col_width, theme, cx)),
                ),
        )
}
