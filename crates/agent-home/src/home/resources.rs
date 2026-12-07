use gpui::Context;
use sid_harness::{
    milestones::{Milestones, State},
    resource::{MemoryPurpose, ResourceEvent, ResourceKey, ResourceKind, ResourceStatus},
    task::By,
};

use super::AgentHome;
use crate::{logic, model::*};

/// Display metadata for a resource the profile makes available to Sid.
pub struct ResourceInfo {
    pub key: ResourceKey,
    pub title: String,
    pub description: String,
}

pub(crate) struct LiveResource {
    pub info: ResourceInfo,
    available: bool,
    pub latest: Option<(usize, ResourceEvent)>,
}

impl LiveResource {
    pub(crate) fn visible(&self) -> bool {
        self.available
            || (self.latest.is_some()
                && (self.info.key.kind != ResourceKind::Memory
                    || self.info.key.id == "conversation"))
    }
}

impl AgentHome {
    pub fn set_resource_catalog(
        &mut self,
        memory: bool,
        catalog: Vec<ResourceInfo>,
        cx: &mut Context<Self>,
    ) {
        for resource in self
            .resources
            .iter_mut()
            .filter(|resource| (resource.info.key.kind == ResourceKind::Memory) == memory)
        {
            resource.available = false;
        }
        for info in catalog {
            let index = self
                .resource_index(&info.key)
                .unwrap_or(self.resources.len());
            if let Some(resource) = self.resources.get_mut(index) {
                resource.info = info;
                resource.available = true;
            } else {
                self.resources.push(LiveResource {
                    info,
                    available: true,
                    latest: None,
                });
            }
        }
        self.refresh_resource_graph();
        cx.notify();
    }

    pub fn live_resources(&mut self, events: Vec<ResourceEvent>, cx: &mut Context<Self>) {
        let Some(mission_id) = self.live_mission_id() else {
            return;
        };
        let Some(mission_index) = self
            .missions
            .iter()
            .position(|mission| mission.id == mission_id)
        else {
            return;
        };
        let mut changed = Vec::new();
        for event in events {
            let key = event.key();
            let index = self.resource_index(&key);
            // Only public vault catalog entries can appear here, even when a private detail
            // was entered with approval. Earlier conversation is its own memory source.
            if key.kind == ResourceKind::Memory
                && key.id != "conversation"
                && !index.is_some_and(|index| self.resources[index].available)
            {
                continue;
            }
            if !self.missions[mission_index].activity.record(event.clone()) {
                continue;
            }
            let status = event.status;
            let index = index.unwrap_or_else(|| {
                let index = self.resources.len();
                self.resources.push(LiveResource {
                    info: ResourceInfo {
                        key,
                        title: event.title.clone(),
                        description: String::new(),
                    },
                    available: false,
                    latest: None,
                });
                index
            });
            self.resources[index].latest = Some((mission_id, event));
            changed.push((NodeId::Live(index), status));
        }
        if changed.is_empty() {
            return;
        }
        self.refresh_resource_graph();
        for (id, status) in changed {
            if !self.nodes.iter().any(|node| node.id == id) {
                continue;
            }
            self.mark_node_hot(id, 2600.0);
            let endpoint = PulseEndpoint::Node(id);
            let (from, to) = if status == ResourceStatus::Started {
                (PulseEndpoint::Sid, endpoint)
            } else {
                (endpoint, PulseEndpoint::Sid)
            };
            self.pulse(from, to, false, 1000.0);
        }
        self.pulse(
            PulseEndpoint::Sid,
            PulseEndpoint::Mission(mission_id),
            false,
            1200.0,
        );
        cx.notify();
    }

    fn resource_index(&self, key: &ResourceKey) -> Option<usize> {
        self.resources
            .iter()
            .position(|resource| resource.info.key == *key)
    }

    fn refresh_resource_graph(&mut self) {
        use std::cmp::Reverse;

        let old_nodes = std::mem::take(&mut self.nodes);
        let mut candidates: Vec<_> = self
            .resources
            .iter()
            .enumerate()
            .filter(|(_, resource)| resource.visible())
            .collect();
        candidates.sort_by_key(|(_, resource)| {
            // Used resources take priority. Give one slot to each category before listing
            // the rest, so that a long tool catalog cannot crowd out all the skills.
            let latest = resource
                .latest
                .as_ref()
                .map(|(id, event)| (*id, event.sequence));
            (
                Reverse(latest),
                resource.info.key.kind == ResourceKind::Skill,
            )
        });
        let mut ordered: Vec<(usize, bool)> = Vec::with_capacity(candidates.len());
        for &(index, resource) in &candidates {
            let kind = resource.info.key.kind;
            if resource.latest.is_some()
                || !ordered
                    .iter()
                    .any(|&(prior, _)| self.resources[prior].info.key.kind == kind)
            {
                ordered.push((index, kind != ResourceKind::Memory));
            }
        }
        for (index, resource) in candidates {
            if !ordered.iter().any(|&(prior, _)| prior == index) {
                ordered.push((index, resource.info.key.kind != ResourceKind::Memory));
            }
        }
        for (is_skill, limit, start) in [(false, 10, -162.0), (true, 8, -146.0)] {
            let ids: Vec<_> = ordered
                .iter()
                .filter(|(_, skill)| *skill == is_skill)
                .take(limit)
                .map(|(index, _)| NodeId::Live(*index))
                .collect();
            let separation = 360.0 / ids.len().max(1) as f32;
            for (position, id) in ids.into_iter().enumerate() {
                let mut node = old_nodes
                    .iter()
                    .find(|node| node.id == id)
                    .copied()
                    .unwrap_or_else(|| NodeRuntime {
                        id,
                        is_skill,
                        angle_deg: 0.0,
                        phase: self.rand_unit() * std::f32::consts::TAU,
                        hot_until_ms: 0.0,
                        x: 0.0,
                        y: 0.0,
                    });
                node.angle_deg = start + position as f32 * separation;
                self.nodes.push(node);
            }
        }
        if self
            .hovered_node
            .is_some_and(|id| !self.nodes.iter().any(|node| node.id == id))
        {
            self.hovered_node = None;
            self.pinned_tip_until = 0.0;
        }

        let mut links = Vec::new();
        for mission in self.missions.iter().rev() {
            for (memory, related) in mission.activity.links() {
                let Some(memory) = self.resource_index(&memory).map(NodeId::Live) else {
                    continue;
                };
                let Some(related) = self.resource_index(related).map(NodeId::Live) else {
                    continue;
                };
                if self.resource(memory).is_some()
                    && self.resource(related).is_some()
                    && !links.contains(&(memory, related))
                {
                    links.push((memory, related));
                }
            }
        }
        self.resource_links = links;
    }

    pub(crate) fn resource(&self, id: NodeId) -> Option<&LiveResource> {
        match id {
            NodeId::Live(index) => self
                .resources
                .get(index)
                .filter(|resource| resource.visible()),
            NodeId::Demo(_) => None,
        }
    }

    pub(crate) fn related_resources(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.resource_links
            .iter()
            .filter_map(move |&(first, second)| {
                if id == first {
                    Some(second)
                } else if id == second {
                    Some(first)
                } else {
                    None
                }
            })
    }

    pub fn live_plan(&mut self, plan: Milestones, cx: &mut Context<Self>) {
        let Some(id) = self.live_mission_id() else {
            return;
        };
        let clock = logic::format_clock(self.now_minutes());
        let Some(mission) = self.missions.iter_mut().find(|mission| mission.id == id) else {
            return;
        };
        if plan.items.is_empty() {
            return;
        }
        self.has_live_plan = true;
        mission.step_index = plan
            .items
            .iter()
            .position(|item| item.state == State::Now)
            .unwrap_or_else(|| plan.items.len().saturating_sub(1));
        mission.steps = plan
            .items
            .into_iter()
            .map(|item| {
                let mut text = item.title;
                if item.by == By::Apps {
                    text.push_str(" · Connected apps");
                }
                if !item.result.is_empty() {
                    text.push_str(" · ");
                    text.push_str(&item.result);
                }
                let state = match item.state {
                    State::Done => StepState::Done,
                    State::Now => StepState::Active,
                    State::Waiting | State::Failed => StepState::Pending,
                };
                let at = (state == StepState::Done).then(|| clock.clone());
                MissionStep {
                    text,
                    node: None,
                    dur_ms: 0.0,
                    state,
                    at,
                }
            })
            .collect();
        cx.notify();
    }
}

pub(crate) fn resource_kind(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::Memory => "Memory",
        ResourceKind::Skill => "Skill",
        ResourceKind::App => "Connected app",
        ResourceKind::Mcp => "MCP",
        ResourceKind::Plugin => "Plugin",
    }
}

pub(crate) fn resource_status(event: &ResourceEvent) -> &'static str {
    if event.purpose.is_some() {
        return "Used";
    }
    match event.status {
        ResourceStatus::Opened => "Opened",
        ResourceStatus::Started => "Running",
        ResourceStatus::Succeeded => "Succeeded",
        ResourceStatus::Failed => "Failed",
    }
}

pub(crate) fn memory_purpose(purpose: MemoryPurpose) -> &'static str {
    match purpose {
        MemoryPurpose::Answer => "To answer the request",
        MemoryPurpose::Personalize => "To personalize the result",
        MemoryPurpose::Choose => "To choose an option",
        MemoryPurpose::Fill => "To fill in a detail",
        MemoryPurpose::Verify => "To verify a detail",
    }
}
