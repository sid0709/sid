use gpui::{Context, Div, FontWeight, IntoElement, Render, Window, div, prelude::*, px};

use crate::{
    canvas::{self, NeuralSnapshot},
    chat,
    data::{MEMORIES, SKILLS},
    hero, missions,
    prompt::PromptSubmit,
    theme::SfTheme,
    today, top_bar,
};

use super::{AgentHome, COMPACT_MAX_WIDTH, side_width};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Pane {
    Chat,
    Today,
    Missions,
    Memory,
}

impl Render for AgentHome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(demo) = &self.demo_view {
            return demo.clone().into_any_element();
        }
        if let Some(pending) = &self.pending_question
            && let Some(at) = pending.auto_at
            && self.now_ms() >= at
            && let Some(choice) = pending.auto.clone()
        {
            self.finish_question(pending.message_id, pending.key, choice);
        }
        self.tick();
        if self.messages.len() != self.scrolled_messages {
            self.scrolled_messages = self.messages.len();
            self.chat_scroll.scroll_to_bottom();
        }
        let width = window.viewport_size().width.to_f64() as f32;
        let height = window.viewport_size().height.to_f64() as f32;
        let compact = width <= COMPACT_MAX_WIDTH;
        let side = side_width(width);
        let hero_width = (if compact {
            width - 28.
        } else if self.showing_demo() {
            width - side * 2. - 88.
        } else {
            width - side - 68.
        })
        .max(80.);
        self.layout(hero_width, compact);
        window.request_animation_frame();
        let theme = SfTheme::get(self.prefs.dark);
        let stage = if compact {
            compact_stage(self, hero_width, theme, cx).into_any_element()
        } else {
            wide_stage(self, hero_width, side, theme, cx).into_any_element()
        };
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(theme.bg)
            .text_color(theme.ink)
            .font_family(".SystemUIFont")
            .text_size(px(13.))
            .on_action(cx.listener(|home, _: &PromptSubmit, window, cx| {
                home.submit_or_focus(window, cx);
            }))
            .child(canvas::background_canvas(
                self.now_ms(),
                self.prefs.calm,
                theme,
            ))
            .child(top_bar::render(self, width, theme, window, cx))
            .child(stage)
            .child(canvas::fx_overlay_canvas(
                self.now_ms(),
                theme,
                self.pulses.clone(),
                self.nodes.clone(),
                self.rects.clone(),
            ))
            .children(hero::render_tooltip(self, width, height, theme))
            .into_any_element()
    }
}

fn wide_stage(
    home: &AgentHome,
    width: f32,
    side: f32,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .flex()
        .gap(px(20.))
        .px(px(24.))
        .pb(px(22.))
        .child(neural(home, theme))
        // The day's plan has items only in the demo; without them the panel is left out.
        .when(home.showing_demo(), |stage| {
            stage.child(today::render(home, side, theme, cx))
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .flex_col()
                .gap(px(20.))
                .child(hero::render(home, width, false, theme, cx))
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .max_h(px(354.))
                        .flex()
                        .flex_col()
                        .child(chat::render(home, width, theme, cx)),
                ),
        )
        .child(missions::render(home, side, theme, cx))
}

fn compact_stage(
    home: &AgentHome,
    width: f32,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let selected = match home.compact_pane {
        Pane::Chat => chat::render(home, width, theme, cx),
        Pane::Today => today::render(home, width, theme, cx),
        Pane::Missions => missions::render(home, width, theme, cx),
        Pane::Memory => memory_pane(home, theme),
    };
    div()
        .id("compact-agent-stage")
        .relative()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .px(px(14.))
        .pb(px(30.))
        .child(neural(home, theme))
        .child(hero::render(home, width, true, theme, cx))
        .child(segmented_control(home, theme, cx))
        .child(div().h(px(560.)).flex().flex_col().child(selected))
}

fn segmented_control(home: &AgentHome, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    div()
        .flex()
        .my(px(8.))
        .p(px(4.))
        .rounded(px(16.))
        .bg(theme.glass2)
        .border_1()
        .border_color(theme.brd)
        .shadow(theme.panel_shadow())
        .children(
            [
                Some((Pane::Chat, "Chat")),
                home.showing_demo().then_some((Pane::Today, "Today")),
                Some((Pane::Missions, "Missions")),
                Some((
                    Pane::Memory,
                    if home.showing_demo() {
                        "Memory"
                    } else {
                        "Activity"
                    },
                )),
            ]
            .into_iter()
            .flatten()
            .map(|(pane, label)| {
                let active = pane == home.compact_pane;
                div()
                    .id(label)
                    .flex_1()
                    .h(px(34.))
                    .rounded(px(12.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .text_color(if active { theme.bg } else { theme.ink2 })
                    .when(active, |tab| tab.bg(theme.ink))
                    .child(label)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        view.compact_pane = pane;
                        cx.notify();
                    }))
            }),
        )
}

fn memory_pane(home: &AgentHome, theme: SfTheme) -> Div {
    use super::resources::{resource_kind, resource_status};
    let demo = home.showing_demo();
    let entries = MEMORIES
        .iter()
        .map(|memory| (memory.label, memory.desc, memory.src))
        .chain(
            SKILLS
                .iter()
                .map(|skill| (skill.label, skill.desc, skill.subtitle)),
        );
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .rounded(px(26.))
        .bg(theme.glass)
        .border_1()
        .border_color(theme.brd)
        .shadow(theme.panel_shadow())
        .child(
            div()
                .px(px(20.))
                .pt(px(18.))
                .pb(px(10.))
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(if demo {
                    "Memory & skills"
                } else {
                    "Mission resources"
                }),
        )
        .child(
            div()
                .id("memory-list")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .when(
                    !demo && !home.resources.iter().any(|resource| resource.visible()),
                    |list| {
                        list.child(
                            div()
                                .px(px(20.))
                                .py(px(8.))
                                .text_color(theme.ink3)
                                .child("Vault notes, skills and connected tools appear here."),
                        )
                    },
                )
                .children(
                    home.resources
                        .iter()
                        .filter(|resource| resource.visible())
                        .map(|resource| {
                            div()
                                .px(px(20.))
                                .py(px(8.))
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(resource.info.title.clone()),
                                )
                                .child(div().text_size(px(11.)).text_color(theme.ink3).child(
                                    format!(
                                        "{} · {}",
                                        resource_kind(resource.info.key.kind),
                                        resource.latest.as_ref().map_or(
                                            "Available",
                                            |(_, event)| {
                                                if event.purpose.is_some() {
                                                    "Used"
                                                } else {
                                                    resource_status(event.status)
                                                }
                                            }
                                        )
                                    ),
                                ))
                        }),
                )
                .children(entries.filter(|_| demo).map(|(label, desc, subtitle)| {
                    div()
                        .px(px(20.))
                        .py(px(8.))
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(label))
                        .child(div().text_color(theme.ink2).child(desc))
                        .child(
                            div()
                                .text_color(theme.ink3)
                                .text_size(px(11.))
                                .child(subtitle),
                        )
                })),
        )
}

fn neural(home: &AgentHome, theme: SfTheme) -> impl IntoElement {
    canvas::stage_neural_canvas(NeuralSnapshot {
        now_ms: home.now_ms(),
        theme,
        hover_id: home.hovered_node,
        ambient: home.ambient.clone(),
        nodes: home.nodes.clone(),
        flows: home.flows.clone(),
        resource_links: home.resource_links.clone(),
        hero_cx: home.hero_cx,
        hero_cy: home.hero_cy,
        rects: home.rects.clone(),
    })
}
