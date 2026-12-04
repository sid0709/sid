use std::f32::consts::TAU;

use gpui::{
    BoxShadow, Context, Div, Focusable as _, FontWeight, IntoElement, Window, WindowControlArea,
    canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px,
};

use crate::{
    AgentHome,
    assets::sf_icon,
    canvas::{lerp_rgba, paint_conic_ring, sky_cyan},
    home::{COMPACT_MAX_WIDTH, side_width},
    logic::{Classified, classify},
    theme::{SfTheme, hex_rgb, rgba_f},
};

pub(crate) fn render(
    home: &AgentHome,
    width: f32,
    theme: SfTheme,
    window: &Window,
    cx: &Context<AgentHome>,
) -> Div {
    let now_ms = home.now_ms();
    let calm = home.prefs.calm;
    let mac_inset = if cfg!(target_os = "macos") && !window.is_fullscreen() {
        66.0
    } else {
        0.0
    };
    let compact = width <= COMPACT_MAX_WIDTH;
    let show_toggle_labels = width >= 1120.0;
    let side_width = side_width(width);
    let show_subtitle = !compact && side_width - mac_inset >= 280.0;
    let (padding, gap) = if compact { (14.0, 10.0) } else { (24.0, 20.0) };

    let prompt_focused = home.prompt.read(cx).focus_handle(cx).is_focused(window);
    let prompt_text = home.prompt.read(cx).text().to_owned();
    let mode_badge = if !prompt_text.trim().is_empty() && !home.listening {
        if home.answering() {
            Some(("Answer", false))
        } else {
            classify(&prompt_text).map(|c| match c {
                Classified::Order(_) => ("Order → mission", true),
                Classified::Chat => ("Chat", false),
            })
        }
    } else {
        None
    };

    let brand = div()
        .h(px(44.0))
        .flex()
        .items_center()
        .gap(px(10.0))
        .window_control_area(WindowControlArea::Drag)
        .when(compact, |brand| brand.flex_1().min_w_0())
        .when(!compact, |brand| {
            brand.w(px(side_width - mac_inset)).flex_none()
        })
        .child(brand_orb(now_ms, calm, theme))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_size(px(17.0))
                .text_color(theme.ink)
                .child("Sid"),
        )
        .when(show_subtitle, |brand| {
            brand.child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .font_weight(FontWeight::MEDIUM)
                    .text_size(px(11.5))
                    .text_color(theme.ink3)
                    .ml(px(2.0))
                    .child("· your slow-living agent"),
            )
        })
        .when(home.has_browser_switch(), |brand| {
            brand.child(browser_mode_button(theme, !compact || width >= 510., cx))
        });
    let tools = div()
        .h(px(44.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(10.0))
        .when(!compact, |tools| tools.w(px(side_width)))
        .child(toggles_pill(home, theme, show_toggle_labels, cx))
        .when(!compact, |tools| tools.child(avatar_badge(theme)));
    let prompt = || command_bar(home, theme, now_ms, prompt_focused, mode_badge, cx);
    if compact {
        return div()
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(gap))
            .pb(px(6.0))
            .pt(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(gap))
                    .pl(px(padding + mac_inset))
                    .pr(px(padding))
                    .child(brand)
                    .child(tools),
            )
            .child(
                div()
                    .flex()
                    .justify_center()
                    .px(px(padding))
                    .child(prompt()),
            );
    }
    div()
        .w_full()
        .h(px(72.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(gap))
        .pl(px(padding + mac_inset))
        .pr(px(padding))
        .child(brand)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_center()
                .child(prompt()),
        )
        .child(tools)
}

fn brand_orb(now_ms: f64, calm: bool, theme: SfTheme) -> impl IntoElement {
    let angle = if calm {
        210.0_f32.to_radians()
    } else {
        210.0_f32.to_radians() + ((now_ms / 9000.0) as f32 * TAU)
    };
    let acc = theme.acc;
    let acc2 = theme.acc2;
    let cyan = sky_cyan();
    let bg = theme.bg;
    let halo = theme.accs;

    div()
        .relative()
        .size(px(26.0))
        .flex_none()
        .rounded_full()
        .shadow(vec![
            BoxShadow {
                color: halo.into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(3.),
            },
            BoxShadow {
                color: theme.accm.into(),
                offset: point(px(0.), px(4.)),
                blur_radius: px(14.),
                spread_radius: px(-2.),
            },
        ])
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let cx = (bounds.origin.x + bounds.size.width * 0.5).to_f64() as f32;
                    let cy = (bounds.origin.y + bounds.size.height * 0.5).to_f64() as f32;
                    paint_conic_ring(window, cx, cy, 10.5, 5.2, angle, 36, |f| {
                        if f < 0.33 {
                            lerp_rgba(acc, acc2, f / 0.33)
                        } else if f < 0.66 {
                            lerp_rgba(acc2, cyan, (f - 0.33) / 0.33)
                        } else {
                            lerp_rgba(cyan, acc, (f - 0.66) / 0.34)
                        }
                    });
                },
            )
            .absolute()
            .inset_0()
            .size_full(),
        )
        .child(div().absolute().inset(px(5.0)).rounded_full().bg(bg))
}

fn command_bar(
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

    pill.child(mic_btn).child(send_btn)
}

fn browser_mode_button(
    theme: SfTheme,
    show_label: bool,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    div()
        .id("sf-to-browser")
        .h(px(36.0))
        .flex_none()
        .px(px(if show_label { 11.0 } else { 9.0 }))
        .rounded(px(22.0))
        .bg(theme.glass)
        .border_1()
        .border_color(theme.brd)
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(11.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.ink2)
        .cursor_pointer()
        .hover(move |s| s.bg(theme.accs).border_color(theme.accm))
        .child(sf_icon("browser", 14.0, theme.acc))
        .when(show_label, |btn| btn.child("Browser"))
        .on_click(cx.listener(|view, _, window, cx| {
            view.request_browser_mode(window, cx);
        }))
}

fn toggles_pill(
    home: &AgentHome,
    theme: SfTheme,
    show_labels: bool,
    cx: &Context<AgentHome>,
) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(2.0))
        .p(px(3.0))
        .rounded(px(22.0))
        .bg(theme.glass)
        .border_1()
        .border_color(theme.brd)
        .child(toggle_btn(
            "tg-humor",
            "smile",
            "Humor",
            home.prefs.humor,
            show_labels,
            theme,
            cx.listener(|view, _, _, cx| view.toggle_humor(cx)),
        ))
        .child(toggle_btn(
            "tg-sound",
            "sound",
            "Sound",
            home.prefs.sound,
            show_labels,
            theme,
            cx.listener(|view, _, _, cx| view.toggle_sound(cx)),
        ))
        .child(toggle_btn(
            "tg-calm",
            "calm",
            "Calm",
            home.prefs.calm,
            show_labels,
            theme,
            cx.listener(|view, _, _, cx| view.toggle_calm(cx)),
        ))
        .child(toggle_btn(
            "tg-dark",
            "moon",
            "Dark",
            home.prefs.dark,
            show_labels,
            theme,
            cx.listener(|view, _, _, cx| view.toggle_dark(cx)),
        ))
}

#[allow(clippy::too_many_arguments)]
fn toggle_btn(
    id: &'static str,
    icon_name: &'static str,
    label: &'static str,
    pressed: bool,
    show_label: bool,
    theme: SfTheme,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let (bg, fg) = if pressed {
        if theme.dark {
            (theme.acc, hex_rgb(0xffffff))
        } else {
            (theme.ink, theme.bg)
        }
    } else {
        (rgba_f(0, 0, 0, 0.0), theme.ink2)
    };

    div()
        .id(id)
        .h(px(30.0))
        .px(px(if show_label { 9.0 } else { 7.0 }))
        .rounded(px(16.0))
        .flex()
        .items_center()
        .gap(px(5.0))
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .bg(bg)
        .text_color(fg)
        .cursor_pointer()
        .when(!pressed, |btn| btn.hover(move |s| s.bg(theme.hair)))
        .child(sf_icon(icon_name, 14.0, fg).opacity(if pressed { 1.0 } else { 0.8 }))
        .when(show_label, |btn| btn.child(label))
        .on_click(on_click)
}

fn avatar_badge(theme: SfTheme) -> Div {
    let (c1, c2, fg) = if theme.dark {
        (hex_rgb(0x2a3160), hex_rgb(0x1a1f38), hex_rgb(0xcfd6ff))
    } else {
        (hex_rgb(0xdfe4ff), hex_rgb(0xf3f5ff), hex_rgb(0x2b3a99))
    };
    div()
        .size(px(34.0))
        .flex_none()
        .rounded_full()
        .bg(linear_gradient(
            135.0,
            linear_color_stop(c1, 0.0),
            linear_color_stop(c2, 1.0),
        ))
        .border_1()
        .border_color(theme.brd)
        .flex()
        .items_center()
        .justify_center()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(12.0))
        .text_color(fg)
        .child("AK")
}
