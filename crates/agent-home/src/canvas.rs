mod effects;

pub(crate) use effects::fx_overlay_canvas;
use std::f32::consts::TAU;

use gpui::{
    Bounds, Corners, IntoElement, PathBuilder, Rgba, Styled, Window, canvas, fill, point, px, size,
};

use crate::{
    assets::textures,
    data::MEMORIES,
    model::{AmbientDot, FlowParticle, NodeId, NodeRuntime, Pulse, SharedRects, pt_of_endpoint},
    theme::{SfTheme, rgba_f},
};

/// A memory-to-skill link: its two ends' ids and the Bezier's start, control and end.
type FlowCurve = (
    &'static str,
    &'static str,
    (f32, f32),
    (f32, f32),
    (f32, f32),
);

fn qpt(p0: (f32, f32), c: (f32, f32), p1: (f32, f32), t: f32) -> (f32, f32) {
    let u = 1.0 - t;
    (
        u * u * p0.0 + 2.0 * u * t * c.0 + t * t * p1.0,
        u * u * p0.1 + 2.0 * u * t * c.1 + t * t * p1.1,
    )
}

/// Full-window drifting aurora blobs + radially masked 26×26 dot grain grid.
pub(crate) fn background_canvas(now_ms: f64, calm: bool, theme: SfTheme) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let w = bounds.size.width.to_f64() as f32;
            let h = bounds.size.height.to_f64() as f32;
            let ox = bounds.origin.x.to_f64() as f32;
            let oy = bounds.origin.y.to_f64() as f32;
            if w <= 1.0 || h <= 1.0 {
                return;
            }

            let tex = textures();
            let t_sec = if calm { 0.0 } else { (now_ms * 0.001) as f32 };
            let aurora_opacity = if theme.dark { 0.55 } else { 0.90 };

            // Three drifting radial aurora blobs matching CSS `.aurora i:nth-child(1..3)`
            let blobs = [
                (
                    tex.aurora_1.clone(),
                    0.46 * w,
                    0.28 * w,
                    0.18 * h,
                    26.0_f32,
                    0.0_f32,
                ),
                (
                    tex.aurora_2.clone(),
                    0.38 * w,
                    0.58 * w,
                    0.40 * h,
                    32.0_f32,
                    -9.0_f32,
                ),
                (
                    tex.aurora_3.clone(),
                    0.34 * w,
                    0.08 * w,
                    0.46 * h,
                    38.0_f32,
                    -4.0_f32,
                ),
            ];

            for (img, base_diam, base_x, base_y, period, delay) in blobs {
                let phase = ((t_sec + delay) / period) * std::f32::consts::PI;
                let k = 0.5 - 0.5 * phase.cos(); // smooth alternate 0..1..0
                let scale = 1.0 + 0.12 * k;
                // Slightly expanded bounds mimic CSS blur(60px) soft reach
                let diam = base_diam * scale * 1.25;
                let dx = 0.06 * w * k;
                let dy = -0.05 * h * k;
                let cx = ox + base_x + base_diam * 0.5 + dx;
                let cy = oy + base_y + base_diam * 0.5 + dy;
                let rect = Bounds::new(
                    point(px(cx - diam * 0.5), px(cy - diam * 0.5)),
                    size(px(diam), px(diam)),
                );
                // Paint soft blob (layer alpha scaled by theme darkness)
                if aurora_opacity > 0.01 {
                    let _ = window.paint_image(rect, Corners::default(), img, 0, false);
                }
            }

            // Subtle 26px dot grain grid with radial mask around (50%, 40%)
            let mcx = w * 0.50;
            let mcy = h * 0.40;
            let rx = w * 0.52;
            let ry = h * 0.52;
            let step = 26.0_f32;
            let mut y = step * 0.5;
            while y < h {
                let ny = (y - mcy) / ry;
                let ny2 = ny * ny;
                if ny2 < 0.76 * 0.76 {
                    let mut x = step * 0.5;
                    while x < w {
                        let nx = (x - mcx) / rx;
                        let dist = (nx * nx + ny2).sqrt();
                        if dist < 0.75 {
                            let mask = if dist <= 0.10 {
                                1.0
                            } else {
                                (1.0 - (dist - 0.10) / 0.65).clamp(0.0, 1.0)
                            };
                            let alpha = 0.075 * mask;
                            if alpha > 0.008 {
                                window.paint_quad(fill(
                                    Bounds::new(
                                        point(px(ox + x), px(oy + y)),
                                        size(px(1.5), px(1.5)),
                                    ),
                                    theme.neu_alpha(alpha),
                                ));
                            }
                        }
                        x += step;
                    }
                }
                y += step;
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

pub(crate) struct NeuralSnapshot {
    pub now_ms: f64,
    pub theme: SfTheme,
    pub hover_id: Option<NodeId>,
    pub ambient: Vec<AmbientDot>,
    pub nodes: Vec<NodeRuntime>,
    pub flows: Vec<FlowParticle>,
    pub resource_links: Vec<(NodeId, NodeId)>,
    pub hero_cx: f32,
    pub hero_cy: f32,
    pub rects: SharedRects,
}

/// Stage-scoped `#neural` canvas: ambient plexus, Skill->Portal links,
/// Memory->Skill curves, dashed Memory ring, and traveling ambient flow beads.
pub(crate) fn stage_neural_canvas(snap: NeuralSnapshot) -> impl IntoElement {
    let rects_pre = snap.rects.clone();
    canvas(
        move |bounds, _, _| {
            rects_pre.borrow_mut().stage = Some(bounds);
        },
        move |bounds, _, window, _| {
            let sox = bounds.origin.x.to_f64() as f32;
            let soy = bounds.origin.y.to_f64() as f32;
            let theme = snap.theme;

            // 1. Ambient plexus lines & dots
            let line_scale = if theme.dark { 0.10 } else { 0.07 };
            let amb = &snap.ambient;
            for i in 0..amb.len() {
                let a = amb[i];
                for b in amb.iter().skip(i + 1) {
                    let dx = a.x - b.x;
                    let dy = a.y - b.y;
                    let d2 = dx * dx + dy * dy;
                    if d2 < 13_000.0 {
                        let alpha = (1.0 - d2 / 13_000.0) * line_scale;
                        if alpha > 0.004 {
                            let mut pb = PathBuilder::stroke(px(0.75));
                            pb.move_to(point(px(sox + a.x), px(soy + a.y)));
                            pb.line_to(point(px(sox + b.x), px(soy + b.y)));
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, theme.neu_alpha(alpha));
                            }
                        }
                    }
                }
            }
            let dot_color = theme.neu_alpha(if theme.dark { 0.30 } else { 0.16 });
            for p in amb {
                let d = p.r * 2.0;
                let mut q = fill(
                    Bounds::new(
                        point(px(sox + p.x - p.r), px(soy + p.y - p.r)),
                        size(px(d), px(d)),
                    ),
                    dot_color,
                );
                q.corner_radii = Corners::all(px(p.r));
                window.paint_quad(q);
            }

            // 2. Hero offset inside stage
            let (hox, hoy) = {
                let r = snap.rects.borrow();
                if let Some(hb) = r.hero {
                    (hb.origin.x.to_f64() as f32, hb.origin.y.to_f64() as f32)
                } else {
                    return;
                }
            };
            let cx = hox + snap.hero_cx;
            let cy = hoy + snap.hero_cy;

            let is_hot = |n: &NodeRuntime| -> bool {
                if n.hot_until_ms > snap.now_ms || snap.hover_id == Some(n.id) {
                    return true;
                }
                if let (Some(hid), Some(id)) = (snap.hover_id.and_then(NodeId::demo), n.id.demo()) {
                    // Check if hovered node links to this node
                    if let Some(m) = MEMORIES.iter().find(|m| m.id == hid) {
                        if m.links.contains(&id) {
                            return true;
                        }
                    } else if MEMORIES
                        .iter()
                        .any(|m| m.id == id && m.links.contains(&hid))
                    {
                        return true;
                    }
                }
                false
            };

            let paint_curve = |window: &mut Window,
                               p0: (f32, f32),
                               p1: (f32, f32),
                               hot_line: bool,
                               bend: f32,
                               dashed: bool|
             -> ((f32, f32), (f32, f32), (f32, f32)) {
                let mx = (p0.0 + p1.0) * 0.5 + (cx - (p0.0 + p1.0) * 0.5) * bend;
                let my = (p0.1 + p1.1) * 0.5 + (cy - (p0.1 + p1.1) * 0.5) * bend;
                let mut pb = PathBuilder::stroke(px(if hot_line { 1.6 } else { 1.0 }));
                if dashed {
                    pb = pb.dash_array(&[px(2.0), px(5.0)]);
                }
                pb.move_to(point(px(p0.0), px(p0.1)));
                pb.curve_to(point(px(p1.0), px(p1.1)), point(px(mx), px(my)));
                if let Ok(path) = pb.build() {
                    let col = if hot_line {
                        theme.acc_alpha(0.55)
                    } else {
                        theme.neu_alpha(if theme.dark { 0.16 } else { 0.11 })
                    };
                    window.paint_path(path, col);
                }
                (p0, (mx, my), p1)
            };

            // Skill -> Center links
            for n in snap.nodes.iter().filter(|n| n.is_skill) {
                let hot_l = is_hot(n);
                paint_curve(window, (hox + n.x, hoy + n.y), (cx, cy), hot_l, 0.0, false);
            }

            // Memory -> Skill curved links (also collect Bezier triples for ambient flow dots)
            let mut flow_curves: Vec<FlowCurve> = Vec::with_capacity(16);
            for mdef in MEMORIES {
                let Some(mn) = snap.nodes.iter().find(|n| n.id == NodeId::Demo(mdef.id)) else {
                    continue;
                };
                let m_hot = is_hot(mn);
                for &sk_id in mdef.links {
                    let Some(sn) = snap.nodes.iter().find(|n| n.id == NodeId::Demo(sk_id)) else {
                        continue;
                    };
                    let s_hot = is_hot(sn);
                    let hot_l = (m_hot && s_hot)
                        || snap.hover_id == Some(NodeId::Demo(mdef.id))
                        || snap.hover_id == Some(NodeId::Demo(sk_id));
                    let (a, c, b) = paint_curve(
                        window,
                        (hox + mn.x, hoy + mn.y),
                        (hox + sn.x, hoy + sn.y),
                        hot_l,
                        0.25,
                        false,
                    );
                    flow_curves.push((mdef.id, sk_id, a, c, b));
                }
            }

            for &(memory, related) in &snap.resource_links {
                let Some(memory) = snap.nodes.iter().find(|node| node.id == memory) else {
                    continue;
                };
                let Some(related) = snap.nodes.iter().find(|node| node.id == related) else {
                    continue;
                };
                let hot = snap.hover_id == Some(memory.id)
                    || snap.hover_id == Some(related.id)
                    || (is_hot(memory) && is_hot(related));
                paint_curve(
                    window,
                    (hox + memory.x, hoy + memory.y),
                    (hox + related.x, hoy + related.y),
                    hot,
                    0.25,
                    false,
                );
            }

            // Dashed memory ring connecting consecutive memory nodes
            let mem_nodes: Vec<&NodeRuntime> = snap
                .nodes
                .iter()
                .filter(|n| !n.is_skill && n.id.demo().is_some())
                .collect();
            for pair in mem_nodes.windows(2) {
                paint_curve(
                    window,
                    (hox + pair[0].x, hoy + pair[0].y),
                    (hox + pair[1].x, hoy + pair[1].y),
                    false,
                    -0.15,
                    true,
                );
            }

            // Ambient glowing flow beads traveling along Memory -> Skill curves
            let tex = textures();
            let dot_img = if theme.dark {
                tex.flow_dot_dark.clone()
            } else {
                tex.flow_dot_light.clone()
            };
            for f in &snap.flows {
                let t = ((snap.now_ms - f.start_ms) / 1600.0) as f32;
                if !(0.0..=1.0).contains(&t) {
                    continue;
                }
                if let Some(&(_, _, a, c, b)) = flow_curves
                    .iter()
                    .find(|(mid, sid, ..)| *mid == f.mem_id && *sid == f.skill_id)
                {
                    let q = qpt(a, c, b, t);
                    let r = 7.0;
                    let _ = window.paint_image(
                        Bounds::new(
                            point(px(q.0 - r), px(q.1 - r)),
                            size(px(r * 2.0), px(r * 2.0)),
                        ),
                        Corners::default(),
                        dot_img.clone(),
                        0,
                        false,
                    );
                }
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

pub(crate) fn paint_circle_stroke(
    window: &mut Window,
    cx: f32,
    cy: f32,
    radius: f32,
    width: f32,
    color: Rgba,
    segments: usize,
) {
    let mut pb = PathBuilder::stroke(px(width));
    for i in 0..=segments {
        let a = (i as f32 / segments as f32) * TAU;
        let p = point(px(cx + radius * a.cos()), px(cy + radius * a.sin()));
        if i == 0 {
            pb.move_to(p);
        } else {
            pb.line_to(p);
        }
    }
    pb.close();
    if let Ok(path) = pb.build() {
        window.paint_path(path, color);
    }
}

/// Paints a smooth spinning conic ring (`brand .orb` or `portal .ring`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_conic_ring(
    window: &mut Window,
    cx: f32,
    cy: f32,
    radius: f32,
    thickness: f32,
    angle_offset: f32,
    segments: usize,
    color_at: impl Fn(f32) -> Rgba,
) {
    let step = TAU / segments as f32;
    for i in 0..segments {
        let f = i as f32 / segments as f32;
        let col = color_at(f);
        if col.a <= 0.005 {
            continue;
        }
        let a0 = angle_offset + i as f32 * step;
        let a1 = a0 + step * 1.15; // slight overlap avoids hairline seams
        let mut pb = PathBuilder::stroke(px(thickness));
        pb.move_to(point(
            px(cx + radius * a0.cos()),
            px(cy + radius * a0.sin()),
        ));
        pb.line_to(point(
            px(cx + radius * a1.cos()),
            px(cy + radius * a1.sin()),
        ));
        if let Ok(path) = pb.build() {
            window.paint_path(path, col);
        }
    }
}

pub(crate) fn lerp_rgba(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba {
        r: a.r + (b.r - a.r) * t,
        g: a.g + (b.g - a.g) * t,
        b: a.b + (b.b - a.b) * t,
        a: a.a + (b.a - a.a) * t,
    }
}

pub(crate) fn sky_cyan() -> Rgba {
    rgba_f(159, 227, 255, 1.0)
}
