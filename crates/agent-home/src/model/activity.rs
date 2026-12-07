use sid_harness::resource::{ResourceEvent, ResourceKey};

#[derive(Default)]
pub(crate) struct MissionActivity {
    events: Vec<ResourceEvent>,
}

impl MissionActivity {
    pub(crate) fn record(&mut self, event: ResourceEvent) -> bool {
        // A mission can move from an app run to a browser run, each with its own sequence.
        if self
            .events
            .iter()
            .rfind(|last| last.run_id == event.run_id)
            .is_some_and(|last| last.sequence >= event.sequence)
        {
            return false;
        }
        self.events.push(event);
        true
    }

    pub(crate) fn history(&self) -> &[ResourceEvent] {
        &self.events
    }

    pub(crate) fn links(&self) -> impl Iterator<Item = (ResourceKey, &ResourceKey)> {
        self.events.iter().filter_map(|event| {
            let related = event.related.as_ref()?;
            self.events
                .iter()
                .any(|other| {
                    other.run_id == event.run_id
                        && other.kind == related.kind
                        && other.id == related.id
                })
                .then(|| (event.key(), related))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sid_harness::resource::{MemoryPurpose, ResourceKind, ResourceStatus};

    fn event(run_id: &str, sequence: usize, kind: ResourceKind, id: &str) -> ResourceEvent {
        ResourceEvent {
            run_id: run_id.into(),
            step: 1,
            sequence,
            kind,
            id: id.into(),
            title: id.into(),
            status: ResourceStatus::Opened,
            purpose: None,
            related: None,
        }
    }

    #[test]
    fn links_wait_for_the_related_resource_to_run_in_the_same_harness_run() {
        use ResourceKind::{App, Memory};

        let mut activity = MissionActivity::default();
        let calendar = event("apps", 1, App, "calendar");
        let mut memory = event("apps", 0, Memory, "field:seat");
        memory.purpose = Some(MemoryPurpose::Choose);
        memory.related = Some(calendar.key());

        assert!(activity.record(memory.clone()));
        assert!(activity.record(event("browser", 0, App, "calendar")));
        assert_eq!(activity.links().count(), 0);
        assert!(activity.record(calendar.clone()));
        assert!(!activity.record(memory.clone()));
        assert_eq!(
            activity.links().collect::<Vec<_>>(),
            [(memory.key(), &calendar.key())]
        );
        assert_eq!(activity.history().len(), 3);
    }
}
