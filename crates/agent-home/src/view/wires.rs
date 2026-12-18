//! The wires over the page (docs/full-agent-harness.md §12.4): what the mission shown has to do with, as the
//! canvas draws it. Each resource is a node in a row, with a wire down to a bus that joins them and a port into the
//! page: blue while the resource is in use, amber and dashed while it asks the person's leave, green once it was
//! used. The harness says which resources those are and how each stands (`board::Wire`). A node says what it is
//! when the pointer rests on it and is no control: what a mission uses is the agent's choice.

use crate::named::Named as _;
use design_tokens::{AGENT_MARK, Hue, full};
use gpui::{
    Bounds, Div, FontWeight, Length, Rgba, SharedString, Window, canvas, div, fill, point,
    prelude::*, px, relative, size,
};
use sid_harness::mission::board::Use;

use super::parts::hint;
use crate::{
    AgentHome,
    assets::sf_icon_w,
    home::{Node, Shape, combined, nodes},
    theme::SfTheme,
};

/// A window this wide has room for the key of the wires.
const KEY_FROM: f32 = 1400.0;
/// The room round a node's column that its share of the bus reaches into, to join the next one's.
const REACH: f32 = 6.0;

/// The nodes of the mission shown.
pub(super) fn board_nodes(home: &AgentHome) -> Vec<Node> {
    let wires = combined(home.shown().map(|mission| &mission.card));
    nodes(&home.catalog, &wires)
}

/// The colour a wire has for how its resource stands.
fn tone(state: Use, theme: SfTheme) -> Rgba {
    match state {
        // The mark's blue, as the canvas draws what is in use.
        Use::Active => AGENT_MARK[3],
        Use::Asking => theme.t.waiting_dot,
        Use::Used => theme.wire,
    }
}

/// The strongest of the states: asking, then in use, then used.
fn strongest(nodes: &[Node]) -> Option<Use> {
    [Use::Asking, Use::Active, Use::Used]
        .into_iter()
        .find(|state| nodes.iter().any(|node| node.state == *state))
}

/// The row of nodes, centred over the page, with the key of the wires at its left in a wide window.
pub(super) fn render(home: &AgentHome, width: f32, theme: SfTheme) -> Div {
    let nodes = board_nodes(home);
    let count = nodes.len();
    let port = strongest(&nodes);
    let row = div()
        .relative()
        .flex()
        .items_start()
        .gap(px(12.))
        .pt(px(6.))
        .children(
            nodes
                .iter()
                .enumerate()
                .map(|(at, node)| column(at, count, node, theme)),
        )
        .children(port.map(|state| port_of(state, theme)));
    div()
        .named(|| "fa-wires".into())
        .relative()
        .flex_none()
        .w_full()
        .h(full::WIRES_HEIGHT)
        .flex()
        .justify_center()
        .child(row)
        .when(width >= KEY_FROM && count > 0, |wires| {
            wires.child(key(theme))
        })
}

/// A node, and its wire down to the bus.
fn column(at: usize, count: usize, node: &Node, theme: SfTheme) -> Div {
    // The bus runs from each node's middle to its neighbours', so that it reaches the first and the last only half
    // way across them, and a single node has none.
    let reach = |end: bool| -> Length {
        if end {
            relative(0.5).into()
        } else {
            px(-REACH).into()
        }
    };
    div()
        .relative()
        .flex_none()
        .h(px(54.))
        .flex()
        .flex_col()
        .items_center()
        .child(pill(at, node, theme))
        .child(wire(node.state, theme))
        .when(count > 1, |column| {
            column.child(
                div()
                    .absolute()
                    .bottom_0()
                    .h(full::WIRE)
                    .left(reach(at == 0))
                    .right(reach(at + 1 == count))
                    .bg(theme.t.hairline_strong),
            )
        })
}

/// The wire under a node: solid for what is in use or used, dashed for what asks.
fn wire(state: Use, theme: SfTheme) -> Div {
    let color = tone(state, theme);
    let base = div().flex_1().w(full::WIRE).rounded(px(1.));
    match state {
        Use::Asking => base.child(
            canvas(
                |_, _, _| (),
                move |bounds, (), window, _| dashes(bounds, color, window),
            )
            .absolute()
            .size_full(),
        ),
        _ => base.bg(color),
    }
}

/// Dashes of 3 with 3 between, down a wire's length.
fn dashes(bounds: Bounds<gpui::Pixels>, color: Rgba, window: &mut Window) {
    let mut y = 0.0;
    let height = f32::from(bounds.size.height);
    while y < height {
        let dash = Bounds::new(
            point(bounds.origin.x, bounds.origin.y + px(y)),
            size(bounds.size.width, px((height - y).min(3.0))),
        );
        window.paint_quad(fill(dash, color));
        y += 6.0;
    }
}

/// The wire into the page from the middle of the bus, in the colour of the strongest state.
fn port_of(state: Use, theme: SfTheme) -> Div {
    let color = tone(state, theme);
    div()
        .absolute()
        .left_0()
        .right_0()
        .bottom(px(-10.))
        .flex()
        .justify_center()
        .child(
            div().relative().w(full::WIRE).h(px(10.)).bg(color).child(
                div()
                    .absolute()
                    .left(px(-5.))
                    .bottom(px(-3.))
                    .w(px(12.))
                    .h(px(5.))
                    .rounded(px(3.))
                    .bg(color),
            ),
        )
}

/// A node: what the resource is called, with a mark of what sort it is and how it stands.
fn pill(at: usize, node: &Node, theme: SfTheme) -> impl IntoElement {
    let t = theme.t;
    let (bg, ring) = match node.state {
        Use::Active => (t.card, tone(node.state, theme)),
        Use::Asking => (t.waiting_wash, t.waiting_dot),
        Use::Used => (t.card, t.hairline_card),
    };
    let name = node.title.clone();
    let help = if node.description.is_empty() {
        name.clone()
    } else {
        format!("{name}: {}", node.description)
    };
    div()
        .id(("fa-node", at))
        .named(move || format!("fa-node-{at}"))
        .relative()
        .flex_none()
        .h(full::NODE_HEIGHT)
        .pl(px(5.))
        .pr(px(11.))
        .flex()
        .items_center()
        .gap(px(6.))
        .rounded_full()
        .bg(bg)
        .shadow(vec![
            gpui::BoxShadow {
                color: ring.into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px(if node.state == Use::Used { 1. } else { 1.5 }),
            },
            gpui::BoxShadow {
                color: gpui::Hsla::from(Rgba {
                    a: 0.06,
                    ..gpui::black().into()
                }),
                offset: point(px(0.), px(1.)),
                blur_radius: px(2.),
                spread_radius: px(0.),
            },
        ])
        .text_size(px(12.))
        .line_height(px(16.))
        .font_weight(if node.state == Use::Active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .text_color(t.ink)
        .whitespace_nowrap()
        .child(mark_of(node, theme))
        .child(SharedString::from(name))
        .child(suffix(node.state, theme))
        .tooltip(hint(help, theme))
}

/// The tile that says what sort of resource a node is: a note for memory, the first letter in a colour of the
/// name's own for the rest.
fn mark_of(node: &Node, theme: SfTheme) -> Div {
    let t = theme.t;
    let tile = div()
        .flex_none()
        .size(px(20.))
        .flex()
        .items_center()
        .justify_center();
    match node.shape {
        Shape::Memory | Shape::Kept => tile
            .rounded_full()
            .bg(t.memory_wash)
            .child(sf_icon_w("doc", 12., "2", t.memory)),
        Shape::Skill | Shape::App | Shape::Tool => {
            let hues = [
                Hue::Blue,
                Hue::Green,
                Hue::Pink,
                Hue::Purple,
                Hue::Cyan,
                Hue::Yellow,
                Hue::Red,
            ];
            let hash = node.title.bytes().fold(0usize, |hash, byte| {
                hash.wrapping_mul(31) + usize::from(byte)
            });
            let tone = hues[hash % hues.len()].tone(theme.dark);
            tile.rounded(px(6.))
                .bg(tone.tray)
                .text_color(tone.ink)
                .text_size(px(10.))
                .line_height(px(10.))
                .font_weight(FontWeight::BOLD)
                .child(SharedString::from(
                    node.title
                        .chars()
                        .next()
                        .map(|letter| letter.to_uppercase().to_string())
                        .unwrap_or_default(),
                ))
        }
    }
}

/// What ends a node: a dot with a halo while it is in use, a question mark while it asks, a tick once it was used.
fn suffix(state: Use, theme: SfTheme) -> Div {
    let t = theme.t;
    match state {
        Use::Active => div()
            .flex_none()
            .size(px(12.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(Rgba {
                a: 0.2,
                ..AGENT_MARK[3]
            })
            .child(div().size(px(6.)).rounded_full().bg(AGENT_MARK[3])),
        Use::Asking => div()
            .flex_none()
            .size(px(15.))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(Rgba {
                a: 0.25,
                ..t.waiting_dot
            })
            .text_color(t.waiting)
            .text_size(px(10.))
            .line_height(px(10.))
            .font_weight(FontWeight::BOLD)
            .child("?"),
        Use::Used => div()
            .flex_none()
            .child(sf_icon_w("check", 12., "2.4", t.success)),
    }
}

/// What the lines stand for, at the left of the wires.
fn key(theme: SfTheme) -> Div {
    let t = theme.t;
    let sample = |mark: Div, words: &'static str| {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(mark)
            .child(words)
    };
    let line = |color: Rgba| div().w(px(12.)).h(px(2.)).rounded(px(1.)).bg(color);
    div()
        .absolute()
        .left(px(6.))
        .top(px(9.))
        .flex()
        .flex_col()
        .gap(px(3.))
        .text_size(px(11.))
        .line_height(px(14.))
        .text_color(t.ink_secondary)
        .child(sample(line(AGENT_MARK[3]), "In use"))
        .child(sample(line(t.waiting_dot), "Asks you"))
        .child(sample(line(theme.wire), "Used"))
}
