//! The resources the board shows (docs/full-agent-harness.md §12.4): the profile's memories, skills, apps and tools,
//! as the window lists them, each with what the missions in view have to do with it, as the harness says
//! (`board::Wire`). Which resource a mission uses is the agent's choice: a node shows it and is no control.

use gpui::Context;
use sid_harness::{
    mission::board::{Card, Use, Wire},
    resource::{ResourceKey, ResourceKind},
};

use super::AgentHome;
use crate::geometry::SLOTS;

/// Display metadata for a resource the profile makes available to Sid.
pub struct ResourceInfo {
    pub key: ResourceKey,
    pub title: String,
    pub description: String,
}

/// How a node is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shape {
    /// A note or a file of the vault.
    Memory,
    /// Something of the person's the list does not show: a private detail, or what was said earlier.
    Kept,
    Skill,
    App,
    Tool,
}

/// A resource on the board.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Node {
    pub title: String,
    pub description: String,
    pub shape: Shape,
    /// What the missions in view have to do with it; none when nothing.
    pub state: Option<Use>,
    /// Memory stands to Sid's left; skills, apps and tools to his right.
    pub left: bool,
    /// Its place among the nodes of its side, and how many they are.
    pub index: usize,
    pub count: usize,
}

/// The strongest of two states: asking, then in use, then used.
fn stronger(a: Use, b: Use) -> Use {
    let rank = |state: Use| match state {
        Use::Asking => 0,
        Use::Active => 1,
        Use::Used => 2,
    };
    if rank(b) < rank(a) { b } else { a }
}

/// The resources of several missions as one list, each with its strongest state.
pub(crate) fn combined<'a>(cards: impl IntoIterator<Item = &'a Card>) -> Vec<Wire> {
    let mut all: Vec<Wire> = Vec::new();
    for wire in cards.into_iter().flat_map(|card| &card.wires) {
        let same = all.iter_mut().find(|known| {
            known.id == wire.id
                && (known.kind == wire.kind || known.kind.is_none() || wire.kind.is_none())
        });
        match same {
            Some(known) => {
                known.state = stronger(known.state, wire.state);
                known.kind = known.kind.or(wire.kind);
                if known.title.is_empty() {
                    known.title.clone_from(&wire.title);
                }
            }
            None => all.push(wire.clone()),
        }
    }
    all
}

/// What a memory the list does not show is called: never by its own name, which may be private.
fn kept_title(id: &str) -> &'static str {
    if id == "conversation" {
        "Earlier conversation"
    } else {
        "A private detail"
    }
}

/// The board's nodes: the profile's resources in the window's order, then what the missions in view use beyond
/// them, at most [`SLOTS`] a side. When a side has more, those in use keep their place and the rest give way.
pub(crate) fn nodes(catalog: &[ResourceInfo], wires: &[Wire]) -> Vec<Node> {
    struct Entry {
        kind: ResourceKind,
        title: String,
        description: String,
        shape: Shape,
        state: Option<Use>,
    }
    let shape_of = |kind: ResourceKind| match kind {
        ResourceKind::Memory => Shape::Memory,
        ResourceKind::Skill => Shape::Skill,
        ResourceKind::App => Shape::App,
        // A key of the Key Vault is a tool of its own (docs/diary-memory-keys.md §6.3).
        ResourceKind::Mcp | ResourceKind::Plugin | ResourceKind::Key => Shape::Tool,
    };
    let mut entries: Vec<Entry> = catalog
        .iter()
        .map(|info| Entry {
            kind: info.key.kind,
            title: info.title.clone(),
            description: info.description.clone(),
            shape: shape_of(info.key.kind),
            state: wires
                .iter()
                .find(|wire| wire.is(info.key.kind, &info.key.id))
                .map(|wire| wire.state),
        })
        .collect();
    for wire in wires {
        let listed = catalog
            .iter()
            .any(|info| wire.is(info.key.kind, &info.key.id));
        if listed {
            continue;
        }
        // A tool only a question names, by an id the list does not have, has no name to show.
        let Some(kind) = wire.kind else {
            continue;
        };
        let memory = kind == ResourceKind::Memory;
        if !memory && wire.title.is_empty() {
            continue;
        }
        entries.push(Entry {
            kind,
            title: if memory {
                kept_title(&wire.id).to_owned()
            } else {
                wire.title.clone()
            },
            description: String::new(),
            shape: if memory { Shape::Kept } else { shape_of(kind) },
            state: Some(wire.state),
        });
    }
    let mut nodes = Vec::new();
    for left in [true, false] {
        let side: Vec<&Entry> = entries
            .iter()
            .filter(|entry| (entry.kind == ResourceKind::Memory) == left)
            .collect();
        let in_use = side.iter().filter(|entry| entry.state.is_some()).count();
        let mut idle_room = SLOTS.saturating_sub(in_use);
        let mut in_use_room = SLOTS;
        let kept: Vec<&Entry> = side
            .into_iter()
            .filter(|entry| {
                let room = if entry.state.is_some() {
                    &mut in_use_room
                } else {
                    &mut idle_room
                };
                let fits = *room > 0;
                *room = room.saturating_sub(1);
                fits
            })
            .collect();
        let count = kept.len();
        nodes.extend(kept.into_iter().enumerate().map(|(index, entry)| Node {
            title: entry.title.clone(),
            description: entry.description.clone(),
            shape: entry.shape,
            state: entry.state,
            left,
            index,
            count,
        }));
    }
    nodes
}

impl AgentHome {
    /// The profile's resources of one sort (its memories, or its skills, apps and tools), as the window lists
    /// them now.
    pub fn set_resource_catalog(
        &mut self,
        memory: bool,
        catalog: Vec<ResourceInfo>,
        cx: &mut Context<Self>,
    ) {
        self.catalog
            .retain(|info| (info.key.kind == ResourceKind::Memory) != memory);
        self.catalog.extend(catalog);
        self.hover_node = None;
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A node as a test says it: its title, its side, its place among how many, its state and its shape.
    type Stands<'a> = (&'a str, bool, usize, usize, Option<Use>, Shape);

    fn info(kind: ResourceKind, id: &str, title: &str) -> ResourceInfo {
        ResourceInfo {
            key: ResourceKey {
                kind,
                id: id.into(),
            },
            title: title.into(),
            description: String::new(),
        }
    }

    fn wire(kind: Option<ResourceKind>, id: &str, title: &str, state: Use) -> Wire {
        Wire {
            kind,
            id: id.into(),
            title: title.into(),
            state,
        }
    }

    #[test]
    fn memory_stands_left_and_the_rest_right_each_with_its_state() {
        let catalog = [
            info(ResourceKind::Skill, "search", "Search the web"),
            info(ResourceKind::Memory, "field:office", "work/office.md"),
            info(ResourceKind::App, "gmail", "Gmail"),
            info(ResourceKind::Mcp, "notes", "Notes"),
        ];
        let wires = [
            wire(Some(ResourceKind::App), "gmail", "Gmail", Use::Active),
            wire(None, "notes", "", Use::Asking),
        ];
        let nodes = nodes(&catalog, &wires);
        let said: Vec<Stands<'_>> = nodes
            .iter()
            .map(|node| {
                (
                    node.title.as_str(),
                    node.left,
                    node.index,
                    node.count,
                    node.state,
                    node.shape,
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                ("work/office.md", true, 0, 1, None, Shape::Memory),
                ("Search the web", false, 0, 3, None, Shape::Skill),
                ("Gmail", false, 1, 3, Some(Use::Active), Shape::App),
                // A question that names a tool by its id alone marks the tool the list has.
                ("Notes", false, 2, 3, Some(Use::Asking), Shape::Tool),
            ]
        );
    }

    #[test]
    fn what_a_mission_uses_beyond_the_list_is_shown_and_a_private_detail_is_not_named() {
        let wires = [
            wire(
                Some(ResourceKind::Memory),
                "field:passport",
                "Passport number",
                Use::Asking,
            ),
            wire(Some(ResourceKind::Memory), "conversation", "", Use::Used),
            wire(Some(ResourceKind::Plugin), "weather", "Weather", Use::Used),
            wire(None, "unknown-tool", "", Use::Asking),
        ];
        let nodes = nodes(&[], &wires);
        let said: Vec<(&str, Shape)> = nodes
            .iter()
            .map(|node| (node.title.as_str(), node.shape))
            .collect();
        assert_eq!(
            said,
            [
                ("A private detail", Shape::Kept),
                ("Earlier conversation", Shape::Kept),
                ("Weather", Shape::Tool),
            ]
        );
    }

    #[test]
    fn a_crowded_side_keeps_what_is_in_use_and_the_first_of_the_rest_in_their_order() {
        let catalog: Vec<ResourceInfo> = (0..12)
            .map(|at| {
                info(
                    ResourceKind::Memory,
                    &format!("field:{at}"),
                    &format!("note {at}"),
                )
            })
            .collect();
        let wires = [wire(
            Some(ResourceKind::Memory),
            "field:10",
            "note 10",
            Use::Used,
        )];
        let nodes = nodes(&catalog, &wires);
        let titles: Vec<&str> = nodes.iter().map(|node| node.title.as_str()).collect();
        assert_eq!(
            titles,
            [
                "note 0", "note 1", "note 2", "note 3", "note 4", "note 5", "note 10"
            ]
        );
        assert!(nodes.iter().all(|node| node.count == SLOTS && node.left));
        assert_eq!(nodes[6].index, 6);
    }

    #[test]
    fn several_missions_resources_are_one_list_with_the_strongest_state() {
        let card = |wires: Vec<Wire>| Card {
            wires,
            ..Card::default()
        };
        let one = card(vec![
            wire(Some(ResourceKind::App), "gmail", "Gmail", Use::Used),
            wire(
                Some(ResourceKind::Skill),
                "search",
                "Search the web",
                Use::Active,
            ),
        ]);
        let two = card(vec![
            wire(None, "gmail", "", Use::Asking),
            wire(
                Some(ResourceKind::Skill),
                "search",
                "Search the web",
                Use::Used,
            ),
        ]);
        let all = combined([&one, &two]);
        let said: Vec<(&str, &str, Use, Option<ResourceKind>)> = all
            .iter()
            .map(|wire| (wire.id.as_str(), wire.title.as_str(), wire.state, wire.kind))
            .collect();
        assert_eq!(
            said,
            [
                ("gmail", "Gmail", Use::Asking, Some(ResourceKind::App)),
                (
                    "search",
                    "Search the web",
                    Use::Active,
                    Some(ResourceKind::Skill)
                ),
            ]
        );
    }
}
