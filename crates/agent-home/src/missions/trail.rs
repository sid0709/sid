use super::*;
use crate::home::{resource_kind, resource_status};

pub(super) fn render_trail(m: &Mission, now_ms: f64, calm: bool, theme: SfTheme) -> Div {
    let include_post = m.phase == MissionPhase::Post || m.status == MissionStatus::Done;
    let total_steps = m.steps.len() + if include_post { m.post.len() } else { 0 };
    let iter = m
        .steps
        .iter()
        .chain(if include_post { m.post.as_slice() } else { &[] })
        .enumerate();

    div()
        .pl(px(18.0))
        .pr(px(16.0))
        .pb(px(12.0))
        .flex()
        .flex_col()
        .child(
            div()
                .mt(px(2.0))
                .mb(px(8.0))
                .text_size(px(10.0))
                .font_weight(FontWeight::BOLD)
                .text_color(theme.ink3)
                .child(SharedString::from(format!(
                    "THINKING TRAIL · STARTED {}",
                    m.started_at
                ))),
        )
        .children(iter.map(|(idx, step)| {
            let is_last = idx + 1 == total_steps;
            let note = step.node.and_then(|nid| {
                if let Some(sk) = SKILLS.iter().find(|s| s.id == nid) {
                    Some(("via skill · ", sk.label))
                } else {
                    MEMORIES
                        .iter()
                        .find(|mem| mem.id == nid)
                        .map(|mem| ("used memory · ", mem.label))
                }
            });

            let dot = match step.state {
                StepState::Done => div()
                    .size(px(13.0))
                    .mt(px(1.0))
                    .rounded_full()
                    .bg(theme.acc)
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(div().size(px(7.0)).rounded_full().bg(theme.glass2))
                    .into_any_element(),
                StepState::Active => div()
                    .mt(px(1.0))
                    .child(spinner(13.0, now_ms, calm, theme))
                    .into_any_element(),
                StepState::Pending => div()
                    .size(px(13.0))
                    .mt(px(1.0))
                    .rounded_full()
                    .bg(theme.glass2)
                    .border(px(1.5))
                    .border_color(theme.ink3)
                    .into_any_element(),
            };

            div()
                .relative()
                .py(px(3.0))
                .flex()
                .items_start()
                .gap(px(9.0))
                .text_size(px(11.5))
                // Vertical connecting hairline between timeline dots
                .when(!is_last, |row| {
                    row.child(
                        div()
                            .absolute()
                            .left(px(5.75))
                            .top(px(17.0))
                            .bottom(px(-4.0))
                            .w(px(1.5))
                            .bg(theme.hair),
                    )
                })
                .child(dot)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_color(if step.state == StepState::Pending {
                                    theme.ink3
                                } else {
                                    theme.ink
                                })
                                .child(SharedString::from(step.text.clone())),
                        )
                        .when_some(note, |col, (prefix, label)| {
                            col.child(
                                div()
                                    .mt(px(1.0))
                                    .flex()
                                    .items_center()
                                    .text_size(px(10.5))
                                    .text_color(theme.ink3)
                                    .child(prefix)
                                    .child(div().text_color(theme.acc).child(label)),
                            )
                        }),
                )
                .when_some(step.at.as_ref(), |row, at| {
                    row.child(
                        div()
                            .flex_none()
                            .text_size(px(10.5))
                            .text_color(theme.ink3)
                            .child(SharedString::from(at.clone())),
                    )
                })
        }))
        .when(!m.activity.history().is_empty(), |trail| {
            trail.child(
                div()
                    .mt(px(8.))
                    .pt(px(6.))
                    .border_t_1()
                    .border_color(theme.hair)
                    .flex()
                    .flex_col()
                    .gap(px(5.))
                    .child(
                        div()
                            .text_size(px(10.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(theme.ink3)
                            .child("RESOURCE ACTIVITY"),
                    )
                    .children(m.activity.history().iter().map(|event| {
                        div()
                            .text_size(px(11.5))
                            .child(div().text_color(theme.ink).child(event.title.clone()))
                            .child(div().text_color(theme.ink3).child(format!(
                                "{} · {}",
                                resource_kind(event.kind),
                                resource_status(event.status),
                            )))
                    })),
            )
        })
}
