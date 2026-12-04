use gpui::Context;
use sid_harness::{
    milestones::{Milestones, State},
    resource::{ResourceEvent, ResourceKind, ResourceStatus},
    task::By,
};

use super::AgentHome;
use crate::{logic, model::*};

impl AgentHome {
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
        for event in events {
            let status = event.status;
            let is_skill = event.kind != ResourceKind::Memory;
            let Some(index) = self.missions[mission_index].activity.record(event) else {
                continue;
            };
            let id = NodeId::Live(index);
            if index == self.nodes.len() {
                self.add_resource_node(id, is_skill);
            }
            self.mark_node_hot(id, 2600.0);
            let endpoint = PulseEndpoint::Node(id);
            let (from, to) = if status == ResourceStatus::Started {
                (PulseEndpoint::Sid, endpoint)
            } else {
                (endpoint, PulseEndpoint::Sid)
            };
            self.pulse(from, to, false, 1000.0);
            self.pulse(
                PulseEndpoint::Sid,
                PulseEndpoint::Mission(mission_id),
                false,
                1200.0,
            );
        }
        cx.notify();
    }

    fn add_resource_node(&mut self, id: NodeId, is_skill: bool) {
        let count = self
            .nodes
            .iter()
            .filter(|node| node.is_skill == is_skill)
            .count();
        let phase = self.rand_unit() * std::f32::consts::TAU;
        self.nodes.push(NodeRuntime {
            id,
            is_skill,
            angle_deg: (if is_skill { -45.0 } else { -146.0 }) + count as f32 * 137.5,
            phase,
            hot_until_ms: 0.0,
            x: 0.0,
            y: 0.0,
        });
    }

    pub(super) fn current_activity(&self) -> Option<&MissionActivity> {
        let id = self.resource_mission?;
        self.missions
            .iter()
            .find(|mission| mission.id == id)
            .map(|mission| &mission.activity)
    }

    pub(crate) fn resource(&self, id: NodeId) -> Option<&ResourceEvent> {
        match id {
            NodeId::Live(index) => self.current_activity()?.node(index),
            NodeId::Demo(_) => None,
        }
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

pub(crate) fn resource_status(status: ResourceStatus) -> &'static str {
    match status {
        ResourceStatus::Opened => "Opened",
        ResourceStatus::Started => "Running",
        ResourceStatus::Succeeded => "Succeeded",
        ResourceStatus::Failed => "Failed",
    }
}
