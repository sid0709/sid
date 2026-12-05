use super::*;

pub(super) fn command_bar(
    home: &AgentHome,
    theme: SfTheme,
    now_ms: f64,
    focused: bool,
    mode_badge: Option<(&'static str, bool)>,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let listening = home.listening;
    let calm = home.prefs.calm;

    let mut pill = div()
        .id("sf-cmd")
        .w_full()
        .max_w(px(640.0))
        .h(px(48.0))
        .rounded(px(24.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .pl(px(18.0))
        .pr(px(6.0))
        .bg(theme.glass2)
        .border_1()
        .border_color(theme.brd)
        .shadow(theme.cmd_shadow(focused))
        .on_click(cx.listener(|view, _, window, cx| {
            view.focus_prompt(window, cx);
        }))
        .child(sf_icon("search", 16.0, theme.ink3));

    if listening {
        // 34 animated vertical waveform bars matching `.wave`
        let t = (now_ms * 0.001) as f32;
        pill = pill.child(
            div()
                .flex_1()
                .min_w_0()
                .h(px(22.0))
                .flex()
                .items_center()
                .gap(px(3.0))
                .overflow_hidden()
                .children((0..34).map(|i| {
                    let delay = -((i as f32 * 0.137) % 0.9);
                    let h_frac = if calm {
                        0.45
                    } else {
                        let phase = ((t + delay) / 0.9) * TAU;
                        0.20 + 0.80 * (0.5 - 0.5 * phase.cos())
                    };
                    div()
                        .flex_1()
                        .max_w(px(4.0))
                        .h(px((22.0 * h_frac).max(4.0)))
                        .rounded(px(2.0))
                        .bg(theme.acc)
                })),
        );
    } else {
        pill = pill.child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(14.5))
                .line_height(px(20.0))
                .text_color(theme.ink)
                .child(home.prompt.clone()),
        );
    }

    if let Some((label, is_order)) = mode_badge {
        pill = pill.child(
            div()
                .flex_none()
                .px(px(9.0))
                .py(px(4.0))
                .rounded(px(20.0))
                .text_size(px(11.0))
                .line_height(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .bg(if is_order { theme.acc } else { theme.hair })
                .text_color(if is_order {
                    hex_rgb(0xffffff)
                } else {
                    theme.ink2
                })
                .child(label),
        );
    }

    // Mic button with expanding ring animation when live
    let mic_ring = if listening && !calm {
        let p = ((now_ms % 1200.0) / 1200.0) as f32;
        let expand = -4.0 - p * 12.0;
        let alpha = 0.7 * (1.0 - p);
        Some(
            div()
                .absolute()
                .inset(px(expand))
                .rounded_full()
                .border_2()
                .border_color(theme.acc_alpha(alpha)),
        )
    } else {
        None
    };

    let mic_btn = div()
        .id("sf-mic")
        .relative()
        .size(px(36.0))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .bg(if listening {
            theme.acc
        } else {
            rgba_f(0, 0, 0, 0.0)
        })
        .hover(move |s| {
            if listening {
                s.bg(theme.acc)
            } else {
                s.bg(theme.accs)
            }
        })
        .children(mic_ring)
        .child(sf_icon(
            "mic",
            19.0,
            if listening {
                hex_rgb(0xffffff)
            } else {
                theme.ink2
            },
        ))
        .on_click(cx.listener(|view, _, window, cx| {
            view.trigger_mic(window, cx);
        }));

    let stop = home.live_running() && home.prompt.read(cx).text().trim().is_empty();
    let send_btn = div()
        .id("sf-send")
        .size(px(36.0))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .bg(theme.acc)
        .shadow(vec![theme.acc_glow_shadow(6.0, 16.0, 0.45)])
        .hover(move |s| s.bg(theme.acc2))
        .child(if stop {
            div()
                .size(px(10.0))
                .rounded(px(2.0))
                .bg(hex_rgb(0xffffff))
                .into_any_element()
        } else {
            sf_icon("sid", 19.0, hex_rgb(0xffffff)).into_any_element()
        })
        .on_click(cx.listener(move |view, _, window, cx| {
            if stop {
                view.stop_live(cx);
            } else {
                view.submit_or_focus(window, cx);
            }
        }));

    // No speech is recognized outside the demo: the microphone shows only there.
    pill.when(home.showing_demo(), |pill| pill.child(mic_btn))
        .child(send_btn)
}
