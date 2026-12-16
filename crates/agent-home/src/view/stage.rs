//! The board (docs/full-agent-harness.md §12.4): Sid in the middle, the profile's resources in two staggered columns
//! beside him, and a circuit's trace from each resource the missions in view have to do with. The harness says
//! which those are and how each stands (`board::Wire`): in use, used, or waiting on the person's leave. A node says
//! what it is on a hover and is no control: what a mission uses is the agent's choice.

use crate::named::Named as _;
use gpui::{
    AnyElement, Context, Div, FontWeight, Rgba, SharedString, Transformation, div, prelude::*, px,
    radians,
};
use sid_harness::mission::{
    agenda::{Section, Source},
    board::{Mood, Standing, Use},
};

mod nodes;

use nodes::{label, node_mark, tip};

use super::parts::panel;
use crate::{
    AgentHome,
    assets::{mark, sf_icon},
    geometry::{self, BOARD, LINE_Y},
    home::{Node, combined, nodes},
    paint::{self, Ring, Trace},
    theme::SfTheme,
};

/// Sid's own line: what he is at, across his missions.
struct Line {
    main: &'static str,
    sub: SharedString,
    dot: Rgba,
    ring: Ring,
}

fn line(home: &AgentHome, theme: SfTheme) -> Line {
    let voice = &home.voice;
    match voice.mood {
        Mood::NeedsYou => Line {
            main: "Needs you",
            sub: "waiting for you".into(),
            dot: theme.acc,
            ring: Ring::NeedsYou,
        },
        Mood::Waiting => Line {
            main: "Waiting",
            sub: "you have the tab".into(),
            dot: theme.warn,
            ring: Ring::Waiting,
        },
        Mood::Working => Line {
            main: "Working",
            sub: if voice.step.is_empty() {
                "getting started".into()
            } else {
                voice.step.clone().into()
            },
            dot: theme.acc,
            ring: Ring::Working,
        },
        Mood::Idle => Line {
            main: "Idle",
            sub: "ready when you are".into(),
            dot: theme.ink3,
            ring: Ring::Idle,
        },
    }
}

/// The board's nodes, with what the missions in view have to do with each.
fn board_nodes(home: &AgentHome) -> Vec<Node> {
    let wires = combined(home.in_view().into_iter().map(|mission| &mission.card));
    nodes(&home.catalog, &wires)
}

/// The traces of the circuit: one from each resource in use, used or asked for, the trunk to Missions while a
/// mission in view has a run going on, and the trunk from Today while something there waits or runs.
fn traces(home: &AgentHome, nodes: &[Node], theme: SfTheme) -> Vec<Trace> {
    let mut traces: Vec<Trace> = nodes
        .iter()
        .filter_map(|node| {
            let (color, width, flow) = match node.state? {
                // What Sid knows flows to him; what he does flows from him.
                Use::Active => (theme.acc, 2.0, Some(!node.left)),
                Use::Asking => (theme.warn, 1.5, None),
                Use::Used => (theme.wire, 1.5, None),
            };
            Some(Trace {
                points: geometry::trace(node.left, node.index, node.count),
                color,
                width,
                flow,
                reach: None,
            })
        })
        .collect();
    let view = home.in_view();
    if home.right.is_open() && view.iter().any(|mission| mission.card.standing.is_live()) {
        let works = view
            .iter()
            .any(|mission| mission.card.standing == Standing::Working);
        traces.push(Trace {
            points: geometry::trunk(true),
            color: if works { theme.acc } else { theme.wire },
            width: if works { 2.0 } else { 1.5 },
            flow: works.then_some(false),
            reach: Some(true),
        });
    }
    let runs = home.day.items.iter().any(|item| {
        item.section == Section::Running && matches!(item.source, Source::TaskRun { .. })
    });
    if home.left.is_open() && (runs || home.day_needs() > 0) {
        traces.push(Trace {
            points: geometry::trunk(false),
            color: if runs { theme.acc } else { theme.wire },
            width: if runs { 2.0 } else { 1.5 },
            flow: runs.then_some(false),
            reach: Some(false),
        });
    }
    traces
}

/// The board with Sid on it, while the stage shows it: painted behind the rest of the screen, which is kept from
/// the frame before while only they move (`view::draw_backdrop`).
pub(super) fn backdrop(home: &AgentHome, theme: SfTheme) -> Option<AnyElement> {
    if !home.quiet() && home.folded {
        return None;
    }
    let nodes = board_nodes(home);
    let said = line(home, theme);
    let now = home.motion_ms();
    let breath = if home.calm {
        1.0
    } else {
        1.0 + 0.018 * ((now / 5000.0) as f32 * std::f32::consts::TAU).sin()
    };
    let board = paint::Board {
        traces: traces(home, &nodes, theme),
        ring: said.ring,
        now_ms: now,
        calm: home.calm,
        theme,
        strokes: home.strokes.clone(),
        breath,
    };
    Some(paint::board(board, home.stage.clone()).into_any_element())
}

/// The board. In the first state it has a room of its own size; beside a conversation it takes the room that is
/// left, never less than it needs to be read.
pub(super) fn render(
    home: &AgentHome,
    first: bool,
    theme: SfTheme,
    cx: &Context<AgentHome>,
) -> Div {
    let nodes = board_nodes(home);
    let said = line(home, theme);
    let room = home.stage.get().map_or(BOARD, |bounds| {
        (
            bounds.size.width.to_f64() as f32,
            bounds.size.height.to_f64() as f32,
        )
    });
    let (scale, dx, dy) = geometry::fit(room.0, room.1);
    let at = |point: (f32, f32)| (dx + point.0 * scale, dy + point.1 * scale);
    let area = div().relative().w_full();
    let area = if first {
        area.flex_none().h(px(BOARD.1))
    } else {
        area.flex_grow()
            .flex_shrink()
            .flex_basis(px(0.))
            .min_h(px(300.))
    };
    let hovered = home
        .hover_node
        .and_then(|index| nodes.get(index).map(|node| (index, node)));
    // The board and Sid are painted behind the screen where this room is (`backdrop`), as they move.
    area.child(paint::place(home.stage.clone()))
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top(px(dy + LINE_Y * scale - 16.0))
                .flex()
                .justify_center()
                .child(
                    div()
                        .h(px(32.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .pl(px(11.))
                        .pr(px(13.))
                        .rounded_full()
                        .bg(theme.card)
                        .border_1()
                        .border_color(theme.hair)
                        .shadow(theme.panel_shadow())
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .whitespace_nowrap()
                        .child(div().size(px(8.)).rounded_full().bg(said.dot))
                        .child(said.main)
                        .child(
                            div()
                                .max_w(px(280.))
                                .truncate()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.ink3)
                                .child(said.sub),
                        ),
                ),
        )
        .children(nodes.iter().enumerate().flat_map(|(index, node)| {
            let spot = at(geometry::slot(node.left, node.index, node.count));
            let lit = node.state.is_some() || home.hover_node == Some(index);
            [
                Some(node_mark(index, node, spot, first, theme, cx)),
                lit.then(|| label(node, spot, theme)),
            ]
            .into_iter()
            .flatten()
        }))
        .children(hovered.map(|(_, node)| {
            tip(
                node,
                at(geometry::slot(node.left, node.index, node.count)),
                theme,
            )
        }))
}

/// The bar over the board: what its marks stand for, and the button that folds it away.
pub(super) fn bar(home: &AgentHome, theme: SfTheme, cx: &Context<AgentHome>) -> Div {
    let sample = |mark: Div, words: &'static str| {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(mark)
            .child(words)
    };
    let ring = |round: bool| {
        div()
            .size(px(9.))
            .border(px(1.5))
            .border_color(theme.ink3)
            .when(round, |ring| ring.rounded_full())
            .when(!round, |ring| ring.rounded(px(3.)))
    };
    div()
        .flex_none()
        .h(px(32.))
        .flex()
        .items_center()
        .gap(px(16.))
        .px(px(2.))
        .text_size(px(12.5))
        .text_color(theme.ink3)
        .child(sample(ring(true), "Memory"))
        .child(sample(ring(false), "Skill, app or tool"))
        .child(sample(
            div().w(px(16.)).h(px(2.)).rounded_full().bg(theme.acc),
            "In use now",
        ))
        .child(sample(
            div().w(px(16.)).h(px(2.)).rounded_full().bg(theme.warn),
            "Asks your leave",
        ))
        .child(div().flex_1())
        .child(
            div()
                .id("fa-fold")
                .named(|| "fa-fold".into())
                .size(px(32.))
                .rounded(px(10.))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(move |style| style.bg(theme.raise))
                .child(
                    sf_icon("chev", 18., theme.ink2).with_transformation(if home.folded {
                        Transformation::default()
                    } else {
                        Transformation::rotate(radians(std::f32::consts::PI))
                    }),
                )
                .on_click(cx.listener(|home, _, _, cx| home.toggle_fold(cx))),
        )
}

/// The board folded to one line: Sid, what he is at, and what he is using or asking for now.
pub(super) fn strip(home: &AgentHome, theme: SfTheme) -> Div {
    let said = line(home, theme);
    let nodes = board_nodes(home);
    let chips = nodes.iter().filter_map(|node| {
        let (bg, ink) = match node.state? {
            Use::Active => (theme.accs, theme.act),
            Use::Asking => (theme.warn_soft, theme.warn),
            Use::Used => return None,
        };
        Some(super::parts::pill(node.title.clone(), bg, ink))
    });
    panel(theme)
        .flex_none()
        .flex_row()
        .items_center()
        .gap(px(12.))
        .min_h(px(56.))
        .px(px(16.))
        .rounded(px(18.))
        .child(mark(26., theme.ink))
        .child(div().font_weight(FontWeight::SEMIBOLD).child(said.main))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(theme.ink3)
                .child(said.sub),
        )
        .children(chips)
}
