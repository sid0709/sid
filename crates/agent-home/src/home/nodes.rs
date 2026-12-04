use super::*;

impl AgentHome {
    pub(crate) fn set_hovered_node(&mut self, id: Option<NodeId>, cx: &mut Context<Self>) {
        self.hovered_node = id;
        if id.is_some() {
            self.pinned_tip_until = 0.0;
        }
        cx.notify();
    }

    pub(crate) fn pin_node_tooltip(&mut self, id: NodeId, cx: &mut Context<Self>) {
        let until = self.now_ms() + 2600.0;
        self.hovered_node = Some(id);
        self.pinned_tip_until = until;
        cx.notify();
    }

    pub(crate) fn mark_node_hot(&mut self, id: NodeId, ms: f64) {
        let until = self.now_ms() + ms;
        if let Some(node) = self.nodes.iter_mut().find(|node| node.id == id) {
            node.hot_until_ms = until;
        }
    }

    pub(super) fn seed_nodes(&mut self) {
        let count = MEMORIES.len() + SKILLS.len();
        let phases = (0..count)
            .map(|_| self.rand_unit() * std::f32::consts::TAU)
            .collect::<Vec<_>>();
        let mut nodes = Vec::with_capacity(count);
        for (index, memory) in MEMORIES.iter().enumerate() {
            nodes.push(NodeRuntime {
                id: NodeId::Demo(memory.id),
                is_skill: false,
                angle_deg: memory.angle_deg,
                phase: phases[index],
                hot_until_ms: 0.0,
                x: 0.0,
                y: 0.0,
            });
        }
        for (index, skill) in SKILLS.iter().enumerate() {
            nodes.push(NodeRuntime {
                id: NodeId::Demo(skill.id),
                is_skill: true,
                angle_deg: skill.angle_deg,
                phase: phases[MEMORIES.len() + index],
                hot_until_ms: 0.0,
                x: 0.0,
                y: 0.0,
            });
        }
        self.nodes = nodes;
    }
}
