use super::*;

fn node_is_hot(home: &AgentHome, n: &NodeRuntime, now_ms: f64) -> bool {
    if n.hot_until_ms > now_ms || home.hovered_node == Some(n.id) {
        return true;
    }
    if home
        .hovered_node
        .is_some_and(|hovered| home.related_resources(hovered).any(|id| id == n.id))
    {
        return true;
    }
    if home.live_running()
        && home
            .resource(n.id)
            .and_then(|resource| resource.latest.as_ref())
            .is_some_and(|(mission, event)| {
                Some(*mission) == home.live_mission_id()
                    && event.status == sid_harness::resource::ResourceStatus::Started
            })
    {
        return true;
    }
    if let (Some(hid), Some(id)) = (home.hovered_node.and_then(NodeId::demo), n.id.demo()) {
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
}

pub(super) fn render_node(
    home: &AgentHome,
    node: &NodeRuntime,
    now_ms: f64,
    width: f32,
    compact: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> impl IntoElement {
    let id = node.id;
    let hot = node_is_hot(home, node, now_ms);
    let demo_skill = SKILLS.iter().find(|skill| Some(skill.id) == id.demo());
    let resource = home.resource(id);
    let icon = demo_skill.map(|skill| skill.icon).or_else(|| {
        resource.and_then(|item| match item.info.key.kind {
            sid_harness::resource::ResourceKind::Memory => None,
            sid_harness::resource::ResourceKind::App => Some("mail"),
            _ => Some("browser"),
        })
    });
    let diameter = if node.is_skill { 28.0 } else { 10.0 };
    let glyph_color = if hot { hex_rgb(0xffffff) } else { theme.acc };
    let marker = div()
        .id(match id {
            NodeId::Demo(name) => gpui::ElementId::Name(name.into()),
            NodeId::Live(index) => ("live-resource", index).into(),
        })
        .absolute()
        .left(px(node.x - diameter * 0.5))
        .top(px(node.y - diameter * 0.5))
        .size(px(diameter))
        .rounded(px(if node.is_skill { 9.0 } else { 5.0 }))
        .border_1()
        .border_color(if hot {
            theme.acc
        } else if node.is_skill {
            theme.brd
        } else {
            theme.neu_alpha(0.45)
        })
        .bg(if hot { theme.acc } else { theme.glass2 })
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .when(hot, |dot| {
            dot.shadow(vec![BoxShadow {
                color: theme.acc_alpha(0.26).into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(12.),
                spread_radius: px(2.),
            }])
        })
        .when_some(icon, |dot, icon| {
            dot.child(sf_icon_w(icon, 15., "1.9", glyph_color))
        })
        .on_hover(cx.listener(move |view, hovered, _, cx| {
            if *hovered || view.hovered_node == Some(id) {
                view.set_hovered_node(hovered.then_some(id), cx);
            }
        }))
        .on_click(cx.listener(move |view, _, _, cx| view.pin_node_tooltip(id, cx)));
    let label = MEMORIES
        .iter()
        .find(|memory| Some(memory.id) == id.demo())
        .map(|memory| memory.label.to_owned())
        .or_else(|| resource.map(|resource| resource.info.title.clone()));
    div()
        .absolute()
        .inset_0()
        .when(!compact && width >= 475., |layer| {
            layer.when_some(label, |layer, title| {
                layer.child(memory_label(node, title, width, hot, theme))
            })
        })
        .child(marker)
}

fn memory_label(node: &NodeRuntime, label: String, width: f32, hot: bool, theme: SfTheme) -> Div {
    let angle = node.angle_deg.to_radians();
    let left = angle.cos() < 0.;
    let vertical = angle.sin();
    let above = vertical < -0.8;
    let below = vertical > 0.5;
    let lateral = !above && !below;
    let edge_space = if left { node.x } else { width - node.x };
    let label_width = if lateral {
        (edge_space - 13.).clamp(0., 102.)
    } else {
        102.
    };
    let x = if above || below {
        node.x - label_width * 0.5
    } else if left {
        node.x - label_width - 9.
    } else {
        node.x + 9.
    };
    let y = if above {
        node.y - 22.
    } else if below {
        node.y + 9.
    } else {
        node.y - 8.
    };
    div()
        .absolute()
        .left(px(x.clamp(4., width - label_width - 4.)))
        .top(px(y))
        .w(px(label_width))
        .text_size(px(10.))
        .line_height(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if hot { theme.acc } else { theme.ink2 })
        .when(above || below, |label| label.text_center())
        .when(lateral && left, |label| label.text_right())
        .child(label)
}
