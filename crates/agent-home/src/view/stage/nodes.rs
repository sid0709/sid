//! A resource on the board: its mark, its name, and what the pointer over it tells. A node shows what the agent
//! chose to use and how that stands; it is no control.

use crate::named::Named as _;
use gpui::{AnyElement, Context, Div, FontWeight, IntoElement, SharedString, div, prelude::*, px};
use sid_harness::mission::board::Use;

use crate::{
    AgentHome,
    assets::sf_icon,
    home::{Node, Shape},
    theme::SfTheme,
};

/// A resource's mark on the board, with what the pointer over it tells.
pub(super) fn node_mark(
    index: usize,
    node: &Node,
    spot: (f32, f32),
    first: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> AnyElement {
    let (edge, fill, ink) = match node.state {
        Some(Use::Active) => (theme.acc, theme.acc, theme.on),
        Some(Use::Asking) => (theme.warn, theme.warn_soft, theme.warn),
        Some(Use::Used) => (theme.acc, theme.card, theme.act),
        None => (theme.hair2, theme.card, theme.ink3),
    };
    let halo = match node.state {
        Some(Use::Active) => vec![theme.ring(theme.accs, 5.0), theme.glow(8.0, 18.0, 0.55)],
        Some(Use::Asking) => vec![theme.ring(theme.warn_soft, 4.0)],
        _ => Vec::new(),
    };
    let shape = match node.shape {
        Shape::Memory => div()
            .size(px(14.))
            .rounded_full()
            .border(px(1.5))
            .border_color(if node.state.is_some() {
                edge
            } else {
                theme.ink3
            })
            .bg(fill)
            .shadow(halo)
            .into_any_element(),
        Shape::Kept => sf_icon(
            "diamond",
            20.,
            if node.state.is_some() {
                edge
            } else {
                theme.ink3
            },
        )
        .into_any_element(),
        Shape::Skill | Shape::App | Shape::Tool => div()
            .size(px(34.))
            .rounded(px(11.))
            .border(px(1.5))
            .border_color(edge)
            .bg(fill)
            .shadow(halo)
            .flex()
            .items_center()
            .justify_center()
            .child(sf_icon(
                match node.shape {
                    Shape::App => "app",
                    Shape::Tool => "tool",
                    _ => "spark",
                },
                17.,
                ink,
            ))
            .into_any_element(),
    };
    div()
        .id(("fa-node", index))
        .named(move || format!("fa-node-{index}"))
        .absolute()
        .left(px(spot.0 - 20.))
        .top(px(spot.1 - 20.))
        .size(px(40.))
        .flex()
        .items_center()
        .justify_center()
        // In the first state the resources wait quietly round Sid.
        .opacity(if first && node.state.is_none() {
            0.55
        } else {
            1.0
        })
        .hover(|style| style.opacity(1.0))
        .on_hover(cx.listener(move |home, hovered: &bool, _, cx| {
            home.hover_node(index, *hovered, cx);
        }))
        .child(shape)
        .into_any_element()
}

/// A resource's name under its mark, or over it on the lowest row, where the trunks pass under.
pub(super) fn label(node: &Node, spot: (f32, f32), theme: SfTheme) -> AnyElement {
    let tall = matches!(node.shape, Shape::Skill | Shape::App | Shape::Tool);
    let lowest = node.count >= 5 && node.index + 1 == node.count;
    let drop = if tall { 22.0 } else { 13.0 };
    div()
        .absolute()
        .left(px(spot.0 - 80.))
        .top(px(if lowest {
            spot.1 - drop - 17.0
        } else {
            spot.1 + drop
        }))
        .w(px(160.))
        .flex()
        .justify_center()
        .child(
            div()
                .max_w(px(160.))
                .truncate()
                .text_size(px(12.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(match node.state {
                    Some(Use::Active) => theme.act,
                    Some(Use::Asking) => theme.warn,
                    _ => theme.ink2,
                })
                .child(SharedString::from(node.title.clone())),
        )
        .into_any_element()
}

/// What a resource is and how it stands, beside it while the pointer is over it.
pub(super) fn tip(node: &Node, spot: (f32, f32), theme: SfTheme) -> Div {
    let what = match node.shape {
        _ if !node.description.is_empty() => node.description.clone(),
        Shape::Memory => "In your Memory Vault".into(),
        Shape::Kept => "Of yours, and not listed here".into(),
        Shape::Skill => "A skill".into(),
        Shape::App => "A connected app".into(),
        Shape::Tool => "A connected tool".into(),
    };
    let (how, ink) = match node.state {
        Some(Use::Asking) => ("Sid asks you before he uses it", theme.warn),
        Some(Use::Active) => ("In use now", theme.act),
        Some(Use::Used) => ("Used by the missions shown", theme.ink2),
        None => ("Sid uses it when a mission needs it", theme.ink2),
    };
    let width = 228.0;
    div()
        .absolute()
        .left(px(if node.left {
            spot.0 + 28.0
        } else {
            spot.0 - 28.0 - width
        }))
        .top(px((spot.1 - 38.0).max(0.0)))
        .w(px(width))
        .flex()
        .flex_col()
        .gap(px(2.))
        .px(px(14.))
        .py(px(12.))
        .rounded(px(14.))
        .bg(theme.card)
        .border_1()
        .border_color(theme.hair)
        .shadow(theme.panel_shadow())
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .truncate()
                .child(SharedString::from(node.title.clone())),
        )
        .child(
            div()
                .text_size(px(12.5))
                .text_color(theme.ink2)
                .line_clamp(2)
                .child(SharedString::from(what)),
        )
        .child(
            div()
                .mt(px(4.))
                .text_size(px(12.5))
                .text_color(ink)
                .child(how),
        )
}
