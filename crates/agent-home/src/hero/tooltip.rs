use super::*;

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

    if let Some(resource) = home.resource(id) {
        use crate::home::resources::{memory_purpose, resource_kind, resource_status};
        let info = &resource.info;
        let latest = resource.latest.as_ref();
        let purpose = latest.and_then(|(_, event)| event.purpose);
        let status = latest.map_or("Available", |(_, event)| {
            if purpose.is_some() {
                "Used"
            } else {
                resource_status(event.status)
            }
        });
        let mission =
            latest.and_then(|(id, _)| home.missions.iter().find(|mission| mission.id == *id));
        let related: Vec<_> = home
            .related_resources(id)
            .filter_map(|node| home.resource(node))
            .take(3)
            .map(|resource| resource.info.title.as_str())
            .collect();
        return Some(
            div()
                .absolute()
                .left(px(x))
                .top(px(y))
                .w(px(244.0))
                .px(px(13.0))
                .py(px(11.0))
                .rounded(px(13.0))
                .bg(theme.glass2)
                .border_1()
                .border_color(theme.brd)
                .shadow(theme.panel_shadow())
                .flex()
                .flex_col()
                .gap(px(4.0))
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.ink3)
                        .child(resource_kind(info.key.kind)),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(info.title.clone()),
                )
                .when(!info.description.is_empty(), |tip| {
                    tip.child(
                        div()
                            .text_size(px(11.0))
                            .text_color(theme.ink2)
                            .line_clamp(3)
                            .child(info.description.clone()),
                    )
                })
                .child(
                    div()
                        .text_size(px(11.0))
                        .text_color(theme.ink3)
                        .child(status),
                )
                .when_some(purpose, |tip, purpose| {
                    tip.child(meta_pair(
                        "Purpose",
                        memory_purpose(purpose).into(),
                        theme.ink,
                        false,
                        theme,
                    ))
                })
                .when_some(mission, |tip, mission| {
                    tip.child(meta_pair(
                        "Mission",
                        mission.title.clone(),
                        theme.ink,
                        false,
                        theme,
                    ))
                })
                .when(!related.is_empty(), |tip| {
                    tip.child(meta_pair(
                        "Used with",
                        related.join(", "),
                        theme.acc,
                        true,
                        theme,
                    ))
                }),
        );
    }

    let id = id.demo()?;
    let in_use: Vec<String> = home
        .missions
        .iter()
        .filter(|m| m.status != MissionStatus::Done && m.nodes.contains(&id))
        .map(|m| m.title.clone())
        .collect();

    let (kind_label, title, desc, src, used, linked_chips): TooltipText =
        if let Some(sk) = SKILLS.iter().find(|s| s.id == id) {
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

/// A node's kind, title, description, source, use count and linked chips.
type TooltipText = (
    &'static str,
    String,
    &'static str,
    Option<&'static str>,
    u32,
    Vec<(&'static str, bool)>,
);
