//! The resources the wires show (docs/full-agent-harness.md §12.4): the profile's memories, skills, apps and tools
//! the mission shown has to do with, named as the window lists them and each with how it stands, as the harness
//! says (`board::Wire`). Which resource a mission uses is the agent's choice: a node shows it and is no control.

use gpui::Context;
use sid_harness::{
    mission::board::{Card, Use, Wire},
    resource::{ResourceKey, ResourceKind},
};

use super::AgentHome;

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

/// A resource of the wires.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Node {
    pub title: String,
    pub description: String,
    pub shape: Shape,
    /// What the mission shown has to do with it.
    pub state: Use,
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

/// The wires' nodes: what the mission shown has to do with, in the order it came upon each, named as the window
/// lists it. A tool only a question names, by an id the list does not have, has no name to show.
pub(crate) fn nodes(catalog: &[ResourceInfo], wires: &[Wire]) -> Vec<Node> {
    let shape_of = |kind: ResourceKind| match kind {
        ResourceKind::Memory => Shape::Memory,
        ResourceKind::Skill => Shape::Skill,
        ResourceKind::App => Shape::App,
        // A key of the Key Vault is a tool of its own (docs/diary-memory-keys.md §6.3).
        ResourceKind::Mcp | ResourceKind::Plugin | ResourceKind::Key => Shape::Tool,
    };
    wires
        .iter()
        .filter_map(|wire| {
            let listed = catalog
                .iter()
                .find(|info| wire.is(info.key.kind, &info.key.id));
            if let Some(info) = listed {
                return Some(Node {
                    title: info.title.clone(),
                    description: info.description.clone(),
                    shape: shape_of(info.key.kind),
                    state: wire.state,
                });
            }
            let kind = wire.kind?;
            let memory = kind == ResourceKind::Memory;
            if !memory && wire.title.is_empty() {
                return None;
            }
            Some(Node {
                title: if memory {
                    kept_title(&wire.id).to_owned()
                } else {
                    wire.title.clone()
                },
                description: String::new(),
                shape: if memory { Shape::Kept } else { shape_of(kind) },
                state: wire.state,
            })
        })
        .collect()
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
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_mission_s_resources_are_named_as_the_list_names_them_in_the_order_it_came_upon_them() {
        let catalog = [
            info(ResourceKind::Skill, "search", "Search the web"),
            info(ResourceKind::Memory, "field:office", "work/office.md"),
            info(ResourceKind::App, "gmail", "Gmail"),
            info(ResourceKind::Mcp, "notes", "Notes"),
        ];
        let wires = [
            wire(Some(ResourceKind::App), "gmail", "Gmail", Use::Active),
            wire(None, "notes", "", Use::Asking),
            wire(Some(ResourceKind::Memory), "field:office", "", Use::Used),
        ];
        let nodes = nodes(&catalog, &wires);
        let said: Vec<(&str, Use, Shape)> = nodes
            .iter()
            .map(|node| (node.title.as_str(), node.state, node.shape))
            .collect();
        assert_eq!(
            said,
            [
                ("Gmail", Use::Active, Shape::App),
                // A question that names a tool by its id alone marks the tool the list has.
                ("Notes", Use::Asking, Shape::Tool),
                ("work/office.md", Use::Used, Shape::Memory),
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
