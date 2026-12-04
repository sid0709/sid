use sid_harness::resource::ResourceEvent;

#[derive(Default)]
pub(crate) struct MissionActivity {
    events: Vec<ResourceEvent>,
    nodes: Vec<usize>,
}

impl MissionActivity {
    pub(crate) fn record(&mut self, event: ResourceEvent) -> Option<usize> {
        if self
            .events
            .last()
            .is_some_and(|last| last.run_id != event.run_id || last.sequence >= event.sequence)
        {
            return None;
        }

        let latest = self.events.len();
        let node = self.nodes.iter().position(|&index| {
            let previous = &self.events[index];
            previous.kind == event.kind && previous.id == event.id
        });
        self.events.push(event);

        if let Some(node) = node {
            self.nodes[node] = latest;
            Some(node)
        } else {
            let node = self.nodes.len();
            self.nodes.push(latest);
            Some(node)
        }
    }

    pub(crate) fn history(&self) -> &[ResourceEvent] {
        &self.events
    }

    pub(crate) fn latest(&self) -> impl Iterator<Item = &ResourceEvent> {
        self.nodes.iter().map(|&index| &self.events[index])
    }

    pub(crate) fn node(&self, node: usize) -> Option<&ResourceEvent> {
        self.nodes.get(node).map(|&index| &self.events[index])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sid_harness::resource::{ResourceKind, ResourceStatus};

    fn event(sequence: usize, kind: ResourceKind, status: ResourceStatus) -> ResourceEvent {
        ResourceEvent {
            run_id: "mission".into(),
            step: sequence as u32 / 2,
            sequence,
            kind,
            id: "resource".into(),
            title: "Resource".into(),
            status,
        }
    }

    #[test]
    fn activity_updates_stable_nodes_and_keeps_each_real_event() {
        use ResourceKind::{App, Mcp, Memory, Plugin, Skill};
        use ResourceStatus::{Failed, Opened, Started, Succeeded};

        let mut activity = MissionActivity::default();
        let events = [
            event(0, Memory, Opened),
            event(1, Skill, Opened),
            event(2, App, Started),
            event(3, App, Succeeded),
            event(4, Mcp, Started),
            event(5, Mcp, Failed),
            event(6, Memory, Opened),
            event(7, Plugin, Started),
        ];
        let nodes = events.clone().map(|event| activity.record(event));
        assert_eq!(
            nodes,
            [
                Some(0),
                Some(1),
                Some(2),
                Some(2),
                Some(3),
                Some(3),
                Some(0),
                Some(4)
            ]
        );
        assert_eq!(activity.history(), events.as_slice());
        assert_eq!(
            activity
                .latest()
                .map(|event| event.sequence)
                .collect::<Vec<_>>(),
            [6, 1, 3, 5, 7]
        );
        assert_eq!(activity.node(2).unwrap().status, Succeeded);
        assert_eq!(activity.node(3).unwrap().status, Failed);
    }

    #[test]
    fn replay_and_other_runs_cannot_replace_current_activity() {
        let mut activity = MissionActivity::default();
        let start = event(0, ResourceKind::App, ResourceStatus::Started);
        let end = event(1, ResourceKind::App, ResourceStatus::Succeeded);
        assert_eq!(activity.record(start.clone()), Some(0));
        assert_eq!(activity.record(end.clone()), Some(0));
        assert_eq!(activity.record(start), None);
        let mut unrelated = event(2, ResourceKind::App, ResourceStatus::Failed);
        unrelated.run_id = "other mission".into();
        assert_eq!(activity.record(unrelated), None);
        assert_eq!(activity.history().len(), 2);
        assert_eq!(activity.node(0), Some(&end));
    }
}
