use super::*;

/// Tapered comet pulses and arrival ripples above the full window.
pub(crate) fn fx_overlay_canvas(
    now_ms: f64,
    theme: SfTheme,
    pulses: Vec<Pulse>,
    nodes: Vec<NodeRuntime>,
    rects: SharedRects,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_bounds, _, window, _| {
            if pulses.is_empty() {
                return;
            }
            let rects_ref = rects.borrow();
            let sid_pt = pt_of_endpoint(crate::model::PulseEndpoint::Sid, &rects_ref, &nodes);
            let tex = textures();
            let head_img = if theme.dark {
                tex.pulse_head_dark.clone()
            } else {
                tex.pulse_head_light.clone()
            };

            for p in &pulses {
                let t = ((now_ms - p.start_ms) / p.dur_ms) as f32;
                if !(0.0..1.25).contains(&t) {
                    continue;
                }
                let a = pt_of_endpoint(p.from, &rects_ref, &nodes);
                let b = pt_of_endpoint(p.to, &rects_ref, &nodes);
                let c = if p.via_sid {
                    sid_pt
                } else {
                    ((a.0 + b.0) * 0.5, a.1.min(b.1) - 60.0)
                };

                let fade = if t > 1.0 {
                    (1.0 - (t - 1.0) / 0.25).clamp(0.0, 1.0)
                } else {
                    (t * 4.0).min(1.0)
                };

                // Faint full quadratic path
                let mut full_pb = PathBuilder::stroke(px(1.2));
                full_pb.move_to(point(px(a.0), px(a.1)));
                full_pb.curve_to(point(px(b.0), px(b.1)), point(px(c.0), px(c.1)));
                if let Ok(path) = full_pb.build() {
                    window.paint_path(path, theme.acc_alpha(0.18 * fade));
                }

                // Smooth quadratic ease-in-out comet head & 14-segment tapered tail
                let head = t.min(1.0);
                let e = if head < 0.5 {
                    2.0 * head * head
                } else {
                    1.0 - (-2.0 * head + 2.0).powi(2) * 0.5
                };
                let tail = (e - 0.22).max(0.0);

                for s in 0..14 {
                    let sf = s as f32 / 14.0;
                    let sf2 = (s + 1) as f32 / 14.0;
                    let t1 = tail + (e - tail) * sf;
                    let t2 = tail + (e - tail) * sf2;
                    let q1 = qpt(a, c, b, t1);
                    let q2 = qpt(a, c, b, t2);
                    let mut seg = PathBuilder::stroke(px(p.width * (0.4 + sf)));
                    seg.move_to(point(px(q1.0), px(q1.1)));
                    seg.line_to(point(px(q2.0), px(q2.1)));
                    if let Ok(path) = seg.build() {
                        window.paint_path(path, theme.acc_alpha(sf * 0.9 * fade));
                    }
                }

                // Bright radial-gradient comet head
                let hpt = qpt(a, c, b, e);
                let hr = 14.0 * (0.55 + 0.45 * fade);
                let _ = window.paint_image(
                    Bounds::new(
                        point(px(hpt.0 - hr), px(hpt.1 - hr)),
                        size(px(hr * 2.0), px(hr * 2.0)),
                    ),
                    Corners::default(),
                    head_img.clone(),
                    0,
                    false,
                );

                // Arrival ripple ring when comet hits target
                if t >= 1.0 {
                    let r_prog = ((t - 1.0) / 0.25).clamp(0.0, 1.0);
                    let rad = 4.0 + r_prog * 18.0;
                    paint_circle_stroke(
                        window,
                        b.0,
                        b.1,
                        rad,
                        1.5,
                        theme.acc_alpha(0.7 * (1.0 - r_prog)),
                        28,
                    );
                }
            }
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}
