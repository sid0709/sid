use super::*;

impl AgentHome {
    pub(crate) fn pick_mission_option(
        &mut self,
        mission_id: usize,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        self.choose_option(mission_id, index);
        cx.notify();
    }

    pub(super) fn choose_option(&mut self, mission_id: usize, index: usize) {
        let ready = self
            .missions
            .iter_mut()
            .find(|mission| mission.id == mission_id)
            .and_then(|mission| {
                if mission.status != MissionStatus::NeedsYou || mission.picked.is_some() {
                    return None;
                }
                mission.picked = Some(index);
                let title = mission.title.clone();
                let choice = mission
                    .options
                    .as_ref()
                    .and_then(|options| options.get(index))
                    .map(|option| option.title.clone())
                    .unwrap_or_default();
                let has_post = !mission.post.is_empty();
                if has_post {
                    mission.phase = MissionPhase::Post;
                    mission.status = MissionStatus::Running;
                    mission.step_index = 0;
                    mission.elapsed_ms = 0.0;
                    if let Some(step) = mission.post.first_mut() {
                        step.state = StepState::Active;
                    }
                }
                Some((title, choice, has_post))
            });
        let Some((title, choice, has_post)) = ready else {
            return;
        };
        if has_post {
            self.set_sid(SidClip::Work, "Working".into(), format!(" · {title}"));
        } else {
            self.finish_mission(mission_id);
        }
        self.push_sid(
            Some("Sid".into()),
            true,
            format!("Great choice. {choice}."),
            None,
        );
        for message in &mut self.messages {
            if let ChatKind::OptionsPrompt {
                mission_id: id,
                selected,
                ..
            } = &mut message.kind
                && *id == mission_id
            {
                *selected = Some(index);
            }
        }
        self.pulse(
            PulseEndpoint::Mission(mission_id),
            PulseEndpoint::Sid,
            false,
            800.0,
        );
    }

    pub(crate) fn focus_mission(&mut self, mission_id: usize, cx: &mut Context<Self>) {
        let until = self.now_ms() + 1400.0;
        if let Some(mission) = self
            .missions
            .iter_mut()
            .find(|mission| mission.id == mission_id)
        {
            mission.open = true;
            mission.flash_until_ms = until;
        }
        cx.notify();
    }

    pub(crate) fn toggle_mission_open(&mut self, mission_id: usize, cx: &mut Context<Self>) {
        if let Some(mission) = self
            .missions
            .iter_mut()
            .find(|mission| mission.id == mission_id)
        {
            mission.open = !mission.open;
        }
        cx.notify();
    }

    pub(super) fn spawn_mission(
        &mut self,
        spec: MissionSpec,
        foreground: bool,
        open: bool,
    ) -> usize {
        let steps = spec
            .steps
            .into_iter()
            .enumerate()
            .map(|(index, step)| MissionStep {
                text: step.text,
                node: step.node,
                dur_ms: step.dur_ms,
                state: if index == 0 {
                    StepState::Active
                } else {
                    StepState::Pending
                },
                at: None,
            })
            .collect::<Vec<_>>();
        let post = spec
            .post
            .into_iter()
            .map(|step| MissionStep {
                text: step.text,
                node: step.node,
                dur_ms: step.dur_ms,
                state: StepState::Pending,
                at: None,
            })
            .collect::<Vec<_>>();
        let mut nodes = Vec::new();
        for step in steps.iter().chain(&post) {
            if let Some(node) = step.node
                && !nodes.contains(&node)
            {
                nodes.push(node);
            }
        }
        let id = self.next_mission;
        self.next_mission += 1;
        let title = spec.title.clone();
        self.missions.insert(
            0,
            Mission {
                id,
                title: spec.title,
                sub: spec.sub,
                icon: spec.icon,
                status: MissionStatus::Running,
                phase: MissionPhase::Pre,
                steps,
                post,
                step_index: 0,
                elapsed_ms: 0.0,
                options: spec.options,
                picked: None,
                open,
                foreground,
                result_kind: spec.result_kind,
                result_text: None,
                started_at: logic::format_clock(self.now_minutes()),
                activity: MissionActivity::default(),
                nodes,
                flash_until_ms: 0.0,
                born_ms: self.now_ms(),
                preview: None,
                taken: false,
            },
        );
        self.set_sid(SidClip::Work, "Working".into(), format!(" · {title}"));
        id
    }

    pub(super) fn finish_question(&mut self, message_id: usize, key: &'static str, choice: String) {
        self.pending_question = None;
        self.answers.insert(key, choice.clone());
        if let Some(message) = self
            .messages
            .iter_mut()
            .find(|message| message.id == message_id)
            && let ChatKind::Question {
                selected, active, ..
            } = &mut message.kind
        {
            *selected = Some(choice.clone());
            *active = false;
        }
        self.push_user(choice);
        let more = self
            .plan
            .as_ref()
            .is_some_and(|plan| self.answers.len() < plan.questions.len());
        if more {
            self.cues
                .push_back(Cue::At(self.now_ms() + 350.0, CueKind::Ask));
        } else {
            self.cues
                .push_back(Cue::At(self.now_ms() + 300.0, CueKind::Spawn));
        }
    }

    pub(super) fn finish_mission(&mut self, mission_id: usize) {
        let Some(mission) = self
            .missions
            .iter_mut()
            .find(|mission| mission.id == mission_id)
        else {
            return;
        };
        if mission.status == MissionStatus::Done {
            return;
        }
        let picked = mission
            .picked
            .and_then(|index| mission.options.as_ref()?.get(index));
        mission.result_text = Some(mission.result_kind.format(picked));
        mission.status = MissionStatus::Done;
        let title = mission.title.clone();
        let result = mission.result_text.clone().unwrap_or_default();
        let foreground = mission.foreground;
        self.set_sid(SidClip::Done, "Done".into(), format!(" · {title}"));
        if foreground && !self.announced.contains(&mission_id) {
            self.announced.push(mission_id);
            self.push_sid(
                Some("Mission complete".into()),
                true,
                format!("Done ✓ {result}"),
                None,
            );
            self.busy = false;
            self.demo = false;
            self.cue_sid(2200.0, SidClip::Idle, "Idle", " · ready when you are");
        }
    }
}
