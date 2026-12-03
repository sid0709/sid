use std::f32::consts::TAU;

use gpui::{
    Bounds, BoxShadow, Context, Corners, Div, FontWeight, IntoElement, PathBuilder, SharedString,
    canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px, size,
};

use crate::{
    AgentHome,
    assets::{sf_icon_w, textures},
    canvas::{paint_circle_stroke, paint_conic_ring},
    data::{MEMORIES, SKILLS},
    model::{MissionStatus, NodeRuntime, SidClip},
    theme::{SfTheme, hex_rgb, rgba_f, rgba_hsla},
};

pub(crate) const HERO_HEIGHT: f32 = 372.0;
pub(crate) const PORTAL_DIAM: f32 = 214.0;
pub(crate) const PORTAL_CENTER_Y: f32 = 172.0;

pub(crate) fn render(
    home: &AgentHome,
    hero_width: f32,
    compact: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let now_ms = home.now_ms();
    let calm = home.prefs.calm;
    let clip = home.sid_clip;
    let rects = home.rects.clone();
    let portal_rects = home.rects.clone();

    let (state_main, state_sub) = home.current_state_label();
    let active_pulse = matches!(
        clip,
        SidClip::Think | SidClip::Listen | SidClip::Work | SidClip::Present
    );
    let dot_color = if clip == SidClip::Done {
        theme.ok
    } else if active_pulse {
        theme.acc
    } else {
        theme.ink3
    };
    let dot_halo = if active_pulse && !calm {
        let p = ((now_ms % 1400.0) / 1400.0) as f32;
        if p < 0.7 {
            let spread = (p / 0.7) * 7.0;
            let a = (1.0 - p / 0.7) * 0.45;
            vec![BoxShadow {
                color: theme.acc_alpha(a).into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(spread),
            }]
        } else {
            vec![]
        }
    } else {
        vec![]
    };

    // Portal visuals painted cleanly in one crisp GPU canvas
    let sid_image = home.active_sid_frame();
    let sid_scale = {
        let dt = (now_ms - home.clip_changed_ms) as f32;
        if calm || dt >= 280.0 || dt < 0.0 {
            1.0
        } else {
            let t = (dt / 280.0).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - t).powi(3);
            0.97 + 0.03 * ease
        }
    };
    let done_elapsed = (now_ms - home.clip_changed_ms) as f32;

    let diameter = if compact { 168.0 } else { PORTAL_DIAM };
    let center_y = if compact { 150.0 } else { PORTAL_CENTER_Y };
    let portal_left = (hero_width - diameter) * 0.5;
    let portal_top = center_y - diameter * 0.5;

    div()
        .relative()
        .w_full()
        .h(px(if compact { 330.0 } else { HERO_HEIGHT }))
        .flex_none()
        // Track hero bounds for neural links & comet endpoints
        .child(
            canvas(
                move |bounds, _, _| {
                    rects.borrow_mut().hero = Some(bounds);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
        // Center Portal + Sid 3D character
        .child(
            div()
                .absolute()
                .left(px(portal_left))
                .top(px(portal_top))
                .size(px(diameter))
                .child(
                    canvas(
                        move |bounds, _, _| {
                            portal_rects.borrow_mut().portal = Some(bounds);
                        },
                        move |bounds, _, window, _| {
                            let cx = (bounds.origin.x + bounds.size.width * 0.5).to_f64() as f32;
                            let cy = (bounds.origin.y + bounds.size.height * 0.5).to_f64() as f32;
                            let r = diameter * 0.5; // 107
                            let t = if calm { 0.0 } else { (now_ms * 0.001) as f32 };
                            let tex = textures();

                            // 1. Breathing outer radial glow (inset: -40px)
                            let breathe = 0.5 - 0.5 * (t / 5.0 * TAU).cos();
                            let glow_scale = 1.0 + 0.07 * breathe;
                            let glow_r = (r + 48.0) * glow_scale;
                            let glow_tex = if theme.dark {
                                tex.portal_glow_dark.clone()
                            } else {
                                tex.portal_glow_light.clone()
                            };
                            let _ = window.paint_image(
                                Bounds::new(
                                    point(px(cx - glow_r), px(cy - glow_r)),
                                    size(px(glow_r * 2.0), px(glow_r * 2.0)),
                                ),
                                Corners::default(),
                                glow_tex.clone(),
                                0,
                                false,
                            );
                            if matches!(clip, SidClip::Done | SidClip::Present) {
                                // Extra bloom pass matching `.glow { opacity: .8 }`
                                let _ = window.paint_image(
                                    Bounds::new(
                                        point(px(cx - glow_r), px(cy - glow_r)),
                                        size(px(glow_r * 2.0), px(glow_r * 2.0)),
                                    ),
                                    Corners::default(),
                                    glow_tex,
                                    0,
                                    false,
                                );
                            }

                            // 2. Outer solid ring (inset: -22px => r = 129)
                            paint_circle_stroke(window, cx, cy, r + 22.0, 1.0, theme.hair, 64);

                            // 3. Slowly counter-rotating dashed outer ring (inset: -36px => r = 143)
                            let dash_r = r + 36.0;
                            let dash_rot = -t / 60.0 * TAU;
                            let mut dash_pb =
                                PathBuilder::stroke(px(1.0)).dash_array(&[px(4.5), px(5.5)]);
                            let segs = 72;
                            for i in 0..=segs {
                                let a = dash_rot + (i as f32 / segs as f32) * TAU;
                                let pt =
                                    point(px(cx + dash_r * a.cos()), px(cy + dash_r * a.sin()));
                                if i == 0 {
                                    dash_pb.move_to(pt);
                                } else {
                                    dash_pb.line_to(pt);
                                }
                            }
                            dash_pb.close();
                            if let Ok(path) = dash_pb.build() {
                                window.paint_path(path, theme.hair);
                            }

                            // 4. Glossy spherical portal disc (214×214) + drop shadow + 1px border
                            let disc_bounds = Bounds::new(
                                point(px(cx - r), px(cy - r)),
                                size(px(PORTAL_DIAM), px(PORTAL_DIAM)),
                            );
                            window.paint_shadows(
                                disc_bounds,
                                Corners::all(px(r)),
                                &[BoxShadow {
                                    color: if theme.dark {
                                        rgba_hsla(0, 0, 0, 0.85)
                                    } else {
                                        rgba_hsla(40, 50, 120, 0.28)
                                    },
                                    offset: point(px(0.), px(26.)),
                                    blur_radius: px(54.),
                                    spread_radius: px(-24.),
                                }],
                            );
                            let disc_tex = if theme.dark {
                                tex.portal_disc_dark.clone()
                            } else {
                                tex.portal_disc_light.clone()
                            };
                            let _ = window.paint_image(
                                disc_bounds,
                                Corners::all(px(r)),
                                disc_tex,
                                0,
                                false,
                            );
                            paint_circle_stroke(window, cx, cy, r - 0.5, 1.0, theme.brd, 72);

                            // 5. Spinning conic accent ring (inset: -10px => r = 117, 3px stroke)
                            let ring_r = r + 10.0;
                            let (period, alpha_mult, present_mode) = match clip {
                                SidClip::Think => (1.4, 1.0, false),
                                SidClip::Work => (3.0, 0.5, false),
                                SidClip::Present => (8.0, 0.9, true),
                                _ => (6.0, 0.28, false),
                            };
                            let ring_angle = (t / period) * TAU - std::f32::consts::FRAC_PI_2;
                            paint_conic_ring(window, cx, cy, ring_r, 3.0, ring_angle, 64, |f| {
                                let a = if present_mode {
                                    let on = (0.0..0.08).contains(&f)
                                        || (0.33..0.41).contains(&f)
                                        || (0.66..0.74).contains(&f);
                                    if on { alpha_mult } else { 0.0 }
                                } else if f >= 0.62 && f <= 0.92 {
                                    let k = if f <= 0.80 {
                                        (f - 0.62) / 0.18
                                    } else {
                                        1.0 - (f - 0.80) / 0.12
                                    };
                                    k * alpha_mult
                                } else {
                                    0.0
                                };
                                theme.acc_alpha(a)
                            });

                            // 6. Listening radial audio bars (28 bars at radius 131)
                            if clip == SidClip::Listen {
                                for i in 0..28 {
                                    let a = (i as f32 / 28.0) * TAU;
                                    let delay = -((i as f32 * 0.23) % 0.7);
                                    let phase = if calm {
                                        0.5
                                    } else {
                                        0.5 - 0.5
                                            * (((t + delay) / 0.7) * std::f32::consts::PI).cos()
                                    };
                                    let len = 4.0 + 12.0 * phase;
                                    let op = 0.4 + 0.6 * phase;
                                    let r0 = 131.0 - len * 0.5;
                                    let r1 = 131.0 + len * 0.5;
                                    let mut pb = PathBuilder::stroke(px(3.0));
                                    pb.move_to(point(px(cx + r0 * a.cos()), px(cy + r0 * a.sin())));
                                    pb.line_to(point(px(cx + r1 * a.cos()), px(cy + r1 * a.sin())));
                                    if let Ok(path) = pb.build() {
                                        window.paint_path(path, theme.acc_alpha(op));
                                    }
                                }
                            }

                            // 7. Working orbiting dots (2 dots on opposite sides of ring_r)
                            if clip == SidClip::Work {
                                let orb_a = (t / 2.6) * TAU - std::f32::consts::FRAC_PI_2;
                                for offset in [0.0_f32, std::f32::consts::PI] {
                                    let a = orb_a + offset;
                                    let ox = cx + ring_r * a.cos();
                                    let oy = cy + ring_r * a.sin();
                                    let orb_bounds = Bounds::new(
                                        point(px(ox - 3.5), px(oy - 3.5)),
                                        size(px(7.0), px(7.0)),
                                    );
                                    window.paint_shadows(
                                        orb_bounds,
                                        Corners::all(px(3.5)),
                                        &[BoxShadow {
                                            color: theme.acc.into(),
                                            offset: point(px(0.), px(0.)),
                                            blur_radius: px(10.),
                                            spread_radius: px(1.),
                                        }],
                                    );
                                    let mut q = gpui::fill(orb_bounds, theme.acc);
                                    q.corner_radii = Corners::all(px(3.5));
                                    window.paint_quad(q);
                                }
                            }

                            // 8. Done burst rings (2 expanding 1.4s ripples)
                            if clip == SidClip::Done
                                && !calm
                                && done_elapsed >= 0.0
                                && done_elapsed < 2800.0
                            {
                                let p = (done_elapsed % 1400.0) / 1400.0;
                                let ease = 1.0 - (1.0 - p).powi(2);
                                let br = r * (1.0 + 0.7 * ease);
                                let ba = 0.9 * (1.0 - ease);
                                paint_circle_stroke(
                                    window,
                                    cx,
                                    cy,
                                    br,
                                    2.0,
                                    theme.acc_alpha(ba),
                                    56,
                                );
                            }

                            // 9. Real animated 3D Sid character (`#sid`: 226×226, bottom: 6px)
                            if let Some((img, frame_idx)) = sid_image.clone() {
                                let sw = (if compact { 186.0 } else { 226.0 }) * sid_scale;
                                let sx = cx - sw * 0.5;
                                let sy = (bounds.origin.y.to_f64() as f32 + PORTAL_DIAM - 6.0) - sw;
                                // Soft contact shadow under Sid's feet
                                let shadow_bounds = Bounds::new(
                                    point(px(cx - 46.0), px(sy + sw - 16.0)),
                                    size(px(92.0), px(14.0)),
                                );
                                window.paint_shadows(
                                    shadow_bounds,
                                    Corners::all(px(7.0)),
                                    &[BoxShadow {
                                        color: rgba_hsla(
                                            40,
                                            30,
                                            20,
                                            if theme.dark { 0.35 } else { 0.16 },
                                        ),
                                        offset: point(px(0.), px(6.)),
                                        blur_radius: px(14.),
                                        spread_radius: px(0.),
                                    }],
                                );
                                let _ = window.paint_image(
                                    Bounds::new(point(px(sx), px(sy)), size(px(sw), px(sw))),
                                    Corners::default(),
                                    img,
                                    frame_idx,
                                    false,
                                );
                            }
                        },
                    )
                    .absolute()
                    .inset_0()
                    .size_full(),
                ),
        )
        // Floating Memory & Skill nodes
        .children(
            home.nodes
                .iter()
                .map(|n| render_node(home, n, now_ms, compact, theme, cx)),
        )
        // State pill centered at top: 296px
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(if compact { 250.0 } else { 296.0 }))
                .flex()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .pl(px(10.0))
                        .pr(px(12.0))
                        .py(px(6.0))
                        .rounded(px(20.0))
                        .bg(theme.glass2)
                        .border_1()
                        .border_color(theme.brd)
                        .shadow(theme.panel_shadow())
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.ink)
                        .child(
                            div()
                                .size(px(8.0))
                                .rounded_full()
                                .bg(dot_color)
                                .shadow(dot_halo),
                        )
                        .child(SharedString::from(state_main))
                        .when(!state_sub.is_empty(), |pill| {
                            pill.child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(theme.ink3)
                                    .child(SharedString::from(state_sub)),
                            )
                        }),
                ),
        )
        // Legend centered at top: 336px
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(if compact { 288.0 } else { 336.0 }))
                .flex()
                .justify_center()
                .gap(px(14.0))
                .text_size(px(10.5))
                .text_color(theme.ink3)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(div().size(px(7.0)).rounded_full().bg(theme.ink3))
                        .child("Memory"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            div()
                                .size(px(9.0))
                                .rounded(px(3.0))
                                .border(px(1.5))
                                .border_color(theme.acc),
                        )
                        .child("Skill"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.0))
                        .child(
                            div()
                                .w(px(14.0))
                                .h(px(2.0))
                                .rounded(px(2.0))
                                .bg(linear_gradient(
                                    90.0,
                                    linear_color_stop(rgba_f(0, 0, 0, 0.0), 0.0),
                                    linear_color_stop(theme.acc, 1.0),
                                )),
                        )
                        .child("Live link to a mission"),
                ),
        )
}

fn node_is_hot(home: &AgentHome, n: &NodeRuntime, now_ms: f64) -> bool {
    if n.hot_until_ms > now_ms || home.hovered_node == Some(n.id) {
        return true;
    }
    if let Some(hid) = home.hovered_node {
        if let Some(m) = MEMORIES.iter().find(|m| m.id == hid) {
            if m.links.contains(&n.id) {
                return true;
            }
        } else if MEMORIES
            .iter()
            .any(|m| m.id == n.id && m.links.contains(&hid))
        {
            return true;
        }
    }
    false
}

fn render_node(
    home: &AgentHome,
    n: &NodeRuntime,
    now_ms: f64,
    compact: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let id = n.id;
    let is_hot = node_is_hot(home, n, now_ms);
    let is_self_hover = home.hovered_node == Some(id);

    if n.is_skill {
        let Some(sk) = SKILLS.iter().find(|s| s.id == id) else {
            return div().into_any_element();
        };
        let box_w = 90.0;
        let dot_size = if is_self_hover { 34.0 } else { 30.0 };
        div()
            .id(SharedString::from(format!("sk-node-{id}")))
            .absolute()
            .left(px(n.x - box_w * 0.5))
            .top(px(n.y - dot_size * 0.5))
            .w(px(box_w))
            .flex()
            .flex_col()
            .items_center()
            .cursor_pointer()
            .on_hover(cx.listener(move |view, hovered, _, cx| {
                view.set_hovered_node(if *hovered { Some(id) } else { None }, cx);
            }))
            .on_click(cx.listener(move |view, _, _, cx| {
                view.pin_node_tooltip(id, cx);
            }))
            .child(
                div()
                    .size(px(dot_size))
                    .rounded(px(10.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(if is_hot { theme.acc } else { theme.glass2 })
                    .border_1()
                    .border_color(if is_hot { theme.acc } else { theme.brd })
                    .shadow(if is_hot {
                        vec![
                            BoxShadow {
                                color: theme.accs.into(),
                                offset: point(px(0.), px(0.)),
                                blur_radius: px(0.),
                                spread_radius: px(6.),
                            },
                            BoxShadow {
                                color: theme.acc_alpha(0.55).into(),
                                offset: point(px(0.), px(0.)),
                                blur_radius: px(16.),
                                spread_radius: px(0.),
                            },
                        ]
                    } else {
                        theme.panel_shadow()
                    })
                    .child(sf_icon_w(
                        sk.icon,
                        15.0,
                        "1.9",
                        if is_hot { hex_rgb(0xffffff) } else { theme.acc },
                    )),
            )
            .when(is_hot || is_self_hover, |col| {
                col.child(
                    div()
                        .mt(px(4.0))
                        .text_size(px(9.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.acc)
                        .child(sk.label),
                )
            })
            .into_any_element()
    } else {
        let Some(mem) = MEMORIES.iter().find(|m| m.id == id) else {
            return div().into_any_element();
        };
        let box_w = 118.0;
        let dot_size = if is_self_hover { 12.5 } else { 10.0 };
        div()
            .id(SharedString::from(format!("mem-node-{id}")))
            .absolute()
            .left(px(n.x - box_w * 0.5))
            .top(px(n.y - dot_size * 0.5))
            .w(px(box_w))
            .flex()
            .flex_col()
            .items_center()
            .cursor_pointer()
            .on_hover(cx.listener(move |view, hovered, _, cx| {
                view.set_hovered_node(if *hovered { Some(id) } else { None }, cx);
            }))
            .on_click(cx.listener(move |view, _, _, cx| {
                view.pin_node_tooltip(id, cx);
            }))
            .child(
                div()
                    .size(px(dot_size))
                    .rounded_full()
                    .bg(if is_hot { theme.acc } else { theme.glass2 })
                    .border_2()
                    .border_color(if is_hot {
                        theme.acc
                    } else {
                        theme.neu_alpha(0.35)
                    })
                    .when(is_hot, |d| {
                        d.shadow(vec![
                            BoxShadow {
                                color: theme.accs.into(),
                                offset: point(px(0.), px(0.)),
                                blur_radius: px(0.),
                                spread_radius: px(6.),
                            },
                            BoxShadow {
                                color: theme.acc_alpha(0.55).into(),
                                offset: point(px(0.), px(0.)),
                                blur_radius: px(16.),
                                spread_radius: px(0.),
                            },
                        ])
                    }),
            )
            .child(
                div()
                    .mt(px(4.0))
                    .px(px(4.0))
                    .rounded(px(6.0))
                    .when(is_hot, |l| l.bg(theme.glass2))
                    .text_size(px(10.5))
                    .line_height(px(13.0))
                    .font_weight(if is_hot {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::MEDIUM
                    })
                    .text_color(if is_hot { theme.acc } else { theme.ink2 })
                    .text_center()
                    .opacity(if compact && !is_hot { 0.0 } else { 1.0 })
                    .child(mem.label),
            )
            .into_any_element()
    }
}

/// Floating glass tooltip (`.tip`) rendered at root level above all columns.
pub(crate) fn render_tooltip(
    home: &AgentHome,
    win_w: f32,
    win_h: f32,
    theme: SfTheme,
) -> Option<Div> {
    let id = home.hovered_node?;
    let n = home.nodes.iter().find(|n| n.id == id)?;
    let hero_b = home.rects.borrow().hero?;

    let screen_x = hero_b.origin.x.to_f64() as f32 + n.x;
    let screen_y = hero_b.origin.y.to_f64() as f32 + n.y;

    let mut x = screen_x + 18.0;
    let mut y = screen_y - 12.0;
    if x + 260.0 > win_w {
        x = screen_x - 268.0;
    }
    if y + 215.0 > win_h {
        y = win_h - 220.0;
    }
    x = x.max(8.0);
    y = y.max(76.0);

    let in_use: Vec<String> = home
        .missions
        .iter()
        .filter(|m| m.status != MissionStatus::Done && m.nodes.contains(&id))
        .map(|m| m.title.clone())
        .collect();

    let (kind_label, title, desc, src, used, linked_chips): (
        &'static str,
        String,
        &'static str,
        Option<&'static str>,
        u32,
        Vec<(&'static str, bool)>,
    ) = if let Some(sk) = SKILLS.iter().find(|s| s.id == id) {
        let linked = MEMORIES
            .iter()
            .filter(|m| m.links.contains(&id))
            .map(|m| (m.label, false))
            .collect();
        (
            "SKILL",
            format!("{} — {}", sk.label, sk.subtitle),
            sk.desc,
            None,
            sk.used,
            linked,
        )
    } else {
        let mem = MEMORIES.iter().find(|m| m.id == id)?;
        let linked = mem
            .links
            .iter()
            .filter_map(|lid| {
                SKILLS
                    .iter()
                    .find(|s| s.id == *lid)
                    .map(|s| (s.label, true))
            })
            .collect();
        (
            "MEMORY",
            mem.label.to_string(),
            mem.desc,
            Some(mem.src),
            mem.used,
            linked,
        )
    };

    Some(
        div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(250.0))
            .px(px(15.0))
            .py(px(14.0))
            .rounded(px(16.0))
            .bg(theme.glass2)
            .border_1()
            .border_color(theme.brd)
            .shadow(theme.tip_shadow())
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(10.0))
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme.acc)
                    .child(kind_label),
            )
            .child(
                div()
                    .mt(px(4.0))
                    .mb(px(6.0))
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.ink)
                    .child(SharedString::from(title)),
            )
            .child(
                div()
                    .text_size(px(12.0))
                    .line_height(px(17.5))
                    .text_color(theme.ink2)
                    .child(desc),
            )
            .child(
                div()
                    .mt(px(10.0))
                    .pt(px(9.0))
                    .border_t_1()
                    .border_color(theme.hair)
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .when_some(src, |col, s| {
                        col.child(meta_pair("Learned", s.to_string(), theme.ink, false, theme))
                    })
                    .child(meta_pair(
                        "Used",
                        format!(
                            "{used}× · last {}",
                            if used > 20 { "today" } else { "this week" }
                        ),
                        theme.ink,
                        false,
                        theme,
                    ))
                    .when(!in_use.is_empty(), |col| {
                        col.child(meta_pair(
                            "Live in",
                            in_use.join(", "),
                            theme.acc,
                            true,
                            theme,
                        ))
                    }),
            )
            .when(!linked_chips.is_empty(), |card| {
                card.child(div().mt(px(8.0)).flex().flex_wrap().gap(px(4.0)).children(
                    linked_chips.into_iter().map(|(label, is_sk)| {
                        div()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(20.0))
                            .bg(if is_sk { theme.accs } else { theme.hair })
                            .text_size(px(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if is_sk { theme.acc } else { theme.ink2 })
                            .child(label)
                    }),
                ))
            }),
    )
}

fn meta_pair(
    k: &'static str,
    v: String,
    val_color: gpui::Rgba,
    bold_val: bool,
    theme: SfTheme,
) -> Div {
    div()
        .flex()
        .items_start()
        .gap(px(10.0))
        .text_size(px(11.0))
        .child(
            div()
                .w(px(52.0))
                .flex_none()
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.ink3)
                .child(k),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(val_color)
                .when(bold_val, |d| d.font_weight(FontWeight::SEMIBOLD))
                .child(SharedString::from(v)),
        )
}
