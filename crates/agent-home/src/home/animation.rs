use super::*;

impl AgentHome {
    pub(super) fn load_clips(&self, cx: &mut Context<Self>) {
        let background = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            if let Some(image) = background
                .spawn(async { decode_clip_first_frame(SidClip::Intro) })
                .await
            {
                let _ = this.update(cx, |home, cx| {
                    home.clips.push((SidClip::Intro, image));
                    cx.notify();
                });
            }
            let clips = [SidClip::Intro, SidClip::Idle].into_iter().chain(
                SidClip::all()
                    .into_iter()
                    .filter(|clip| !matches!(clip, SidClip::Intro | SidClip::Idle)),
            );
            for clip in clips {
                let Some(image) = background.spawn(async move { decode_clip(clip) }).await else {
                    continue;
                };
                if this
                    .update(cx, |home, cx| {
                        home.clips.retain(|(current, _)| *current != clip);
                        home.clips.push((clip, image));
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn sync_prompt_colors(&self, cx: &mut Context<Self>) {
        let theme = SfTheme::get(self.prefs.dark);
        self.prompt.update(cx, |prompt, cx| {
            prompt.set_colors(theme.acc.into(), theme.ink3.into());
            cx.notify();
        });
    }

    pub(super) fn tick(&mut self) {
        let now = self.now_ms();
        let dt = (now - self.last_tick).clamp(0.0, 80.0) as f32;
        self.last_tick = now;
        if self.pinned_tip_until > 0.0 && now > self.pinned_tip_until {
            self.hovered_node = None;
            self.pinned_tip_until = 0.0;
        }
        if self.showing_demo() {
            self.tick_missions(dt, now);
            self.tick_pops(now);
        }
        if !self.live_running() {
            self.tick_cues(now);
        }
        self.tick_flows(now);
        self.pulses
            .retain(|pulse| now - pulse.start_ms < pulse.dur_ms * 1.25);
        if self.sid_clip == SidClip::Intro && now - self.clip_changed_ms > 6200.0 {
            self.set_sid(SidClip::Idle, "Idle".into(), " · ready when you are".into());
        }
    }

    pub(super) fn tick_missions(&mut self, dt: f32, now: f64) {
        let mut finished = Vec::new();
        let mut needs = Vec::new();
        let mut hot = Vec::new();
        for mission in &mut self.missions {
            if mission.status != MissionStatus::Running {
                continue;
            }
            let Some(step) = mission.active_steps().get(mission.step_index) else {
                if mission.phase == MissionPhase::Pre
                    && mission.options.is_some()
                    && mission.picked.is_none()
                {
                    mission.status = MissionStatus::NeedsYou;
                    mission.flash_until_ms = now + 1600.0;
                    needs.push((mission.id, mission.title.clone(), mission.foreground));
                } else {
                    finished.push(mission.id);
                }
                continue;
            };
            let duration = step.dur_ms;
            mission.elapsed_ms += dt;
            if mission.elapsed_ms >= duration {
                let clock = logic::format_clock(START_MINUTES + now / 60_000.0);
                let index = mission.step_index;
                let node = {
                    let step = &mut mission.active_steps_mut()[index];
                    step.state = StepState::Done;
                    step.at = Some(clock);
                    step.node
                };
                if let Some(node) = node {
                    hot.push(node);
                }
                mission.step_index += 1;
                mission.elapsed_ms = 0.0;
                let done_phase = mission.step_index >= mission.active_steps().len();
                if done_phase {
                    if mission.phase == MissionPhase::Pre
                        && mission.options.is_some()
                        && mission.picked.is_none()
                    {
                        mission.status = MissionStatus::NeedsYou;
                        mission.flash_until_ms = now + 1600.0;
                        needs.push((mission.id, mission.title.clone(), mission.foreground));
                    } else {
                        finished.push(mission.id);
                    }
                } else {
                    let next = mission.step_index;
                    if let Some(step) = mission.active_steps_mut().get_mut(next) {
                        step.state = StepState::Active;
                        if let Some(node) = step.node {
                            hot.push(node);
                        }
                    }
                }
            }
        }
        for node in hot {
            self.mark_node_hot(NodeId::Demo(node), 1800.0);
        }
        for (id, title, foreground) in needs {
            self.set_sid(
                SidClip::Present,
                "Options ready".into(),
                format!(" · {title}"),
            );
            self.pulse(PulseEndpoint::Sid, PulseEndpoint::Mission(id), false, 900.0);
            if foreground && !self.announced.contains(&id) {
                self.announce_options(id);
            }
        }
        for id in finished {
            self.finish_mission(id);
        }
    }

    pub(super) fn tick_flows(&mut self, now: f64) {
        if self.showing_demo() && !self.prefs.calm && self.rand_unit() < 0.02 {
            let index = (self.rand_unit() * MEMORIES.len() as f32) as usize % MEMORIES.len();
            let memory = MEMORIES[index];
            if let Some(skill) = memory.links.first().copied() {
                self.flows.push(FlowParticle {
                    mem_id: memory.id,
                    skill_id: skill,
                    start_ms: now,
                });
            }
        }
        self.flows.retain(|flow| now - flow.start_ms < 1600.0);
        if self.ambient.is_empty() {
            let width = 1200.0_f32;
            let height = 700.0_f32;
            let count = ((width * height) / 16_000.0).min(90.0) as usize;
            let mut dots = Vec::with_capacity(count);
            for _ in 0..count {
                dots.push(AmbientDot {
                    x: self.rand_unit() * width,
                    y: self.rand_unit() * height,
                    vx: (self.rand_unit() - 0.5) * 0.12,
                    vy: (self.rand_unit() - 0.5) * 0.12,
                    r: self.rand_unit() * 1.4 + 0.6,
                });
            }
            self.ambient = dots;
        }
        let speed = if self.prefs.calm { 0.25 } else { 1.0 };
        for dot in &mut self.ambient {
            dot.x += dot.vx * speed;
            dot.y += dot.vy * speed;
            if dot.x < 0.0 || dot.x > 1400.0 {
                dot.vx = -dot.vx;
            }
            if dot.y < 0.0 || dot.y > 900.0 {
                dot.vy = -dot.vy;
            }
        }
    }

    pub(super) fn set_sid(&mut self, clip: SidClip, main: String, sub: String) {
        let now = self.now_ms();
        if self.sid_clip != clip {
            self.sid_clip = clip;
            self.clip_changed_ms = now;
        }
        self.label_main = main;
        self.label_sub = sub;
    }

    pub(super) fn cue_sid(&mut self, delay: f64, clip: SidClip, main: &str, sub: &str) {
        let at = self.now_ms() + delay;
        self.cues
            .push_back(Cue::At(at, CueKind::SetSid(clip, main.into(), sub.into())));
    }

    pub(super) fn pulse(
        &mut self,
        from: PulseEndpoint,
        to: PulseEndpoint,
        via_sid: bool,
        dur_ms: f64,
    ) {
        let start_ms = self.now_ms();
        self.pulses.push(Pulse {
            from,
            to,
            via_sid,
            start_ms,
            dur_ms,
            width: 2.4,
        });
    }

    pub(super) fn fresh_id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub(super) fn rand_unit(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.rng >> 8) as f32 / 16_777_216.0
    }

    pub(super) fn layout(&mut self, hero_w: f32, compact: bool) {
        let cx = hero_w * 0.5;
        let cy = if compact {
            150.0
        } else {
            hero::PORTAL_CENTER_Y
        };
        let narrow = hero_w < 520.0;
        let rx_m = if narrow {
            (hero_w * 0.5 - 38.0).clamp(82.0, 186.0)
        } else {
            (hero_w * 0.5 - 56.0).min(258.0)
        };
        let ry_m = if narrow { 132.0 } else { 156.0 };
        let rx_s = if narrow { 124.0 } else { 168.0 };
        let ry_s = if narrow { 104.0 } else { 126.0 };
        let wobble = if self.prefs.calm { 0.0 } else { 1.0 };
        let t = self.now_ms();
        for node in &mut self.nodes {
            let (rx, ry) = if node.is_skill {
                (rx_s, ry_s)
            } else {
                (rx_m, ry_m)
            };
            let angle = node.angle_deg.to_radians();
            node.x = cx
                + angle.cos() * rx
                + ((t * 0.0006) + f64::from(node.phase)).sin() as f32 * 2.0 * wobble;
            node.y = cy
                + angle.sin() * ry
                + ((t * 0.0005) + f64::from(node.phase) * 1.3).cos() as f32 * 2.0 * wobble;
        }
        self.hero_cx = cx;
        self.hero_cy = cy;
    }
}
