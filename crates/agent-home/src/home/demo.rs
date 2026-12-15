use super::*;

impl AgentHome {
    pub(super) fn seed_missions(&mut self) {
        self.spawn_ready(
            "Reply to Minji · Q4 deck",
            "Gmail · due 5 PM · deck v7",
            "mail",
            vec![
                done_step("Reading thread (6 emails)", "email", "9:46 AM"),
                live_step("Pulling Q4-deck-v7.pdf from Drive", "email", 9000.0),
                wait_step("Drafting in your tone", "m8", 9000.0),
                wait_step("Polishing 3 drafts", "email", 5000.0),
            ],
            Some(vec![
                data::opt_big("Brief", "“Attached v7 — Best, Andrew”", "Brief", None, true),
                data::opt_big("Warm", "Thanks + 2 highlights", "Warm", None, false),
                data::opt_big("Detailed", "Changes since v6", "Detail", None, false),
            ]),
            vec![step("Sending with attachment", "email", 1400.0)],
            ResultKind::MinjiDeck,
            MissionStatus::Running,
            1,
            3000.0,
        );
        self.spawn_ready(
            "Jeju trip · Dec 12–14",
            "2 adults · window seats",
            "plane",
            vec![
                done_step("Recalled: window seat · Amex for travel", "m2", "9:49 AM"),
                live_step("Searching Korean Air, Asiana, Jeju Air", "travel", 7000.0),
                wait_step("Comparing 14 fares & seat maps", "price", 12000.0),
                wait_step("Holding 3 best fares", "travel", 5000.0),
            ],
            Some(vec![
                data::opt_big(
                    "Korean Air KE1203",
                    "08:10 · 12A & 12B",
                    "$92",
                    Some("per person"),
                    true,
                ),
                data::opt_big(
                    "Jeju Air 7C113",
                    "09:05 · 14F & 14E",
                    "$61",
                    Some("per person"),
                    false,
                ),
                data::opt_big(
                    "Asiana OZ8915",
                    "11:20 · 9A & 9B",
                    "$88",
                    Some("per person"),
                    false,
                ),
            ]),
            vec![
                step("Booking window seats", "travel", 1500.0),
                step("Paying with Amex ••1007", "m7", 1100.0),
                step("Adding to calendar", "calendar", 800.0),
            ],
            ResultKind::JejuTrip,
            MissionStatus::Running,
            1,
            2500.0,
        );
        self.spawn_ready(
            "Anniversary gift for Sora",
            "Ceramics · under $60 · by Dec 2",
            "bag",
            vec![
                done_step("Recalled: Sora loves ceramics", "m1", "9:12 AM"),
                done_step("Searched 6 Seoul ceramic studios", "shopping", "9:18 AM"),
                done_step("Compared 31 items & reviews", "price", "9:24 AM"),
                done_step("Picked 3 within budget", "shopping", "9:30 AM"),
            ],
            Some(vec![
                data::opt_img("Celadon moon vase", "$48 · Icheon studio", "vase", true),
                data::opt_img("Tea set for two", "$56 · handmade", "teaset", false),
                data::opt_img("Pottery class for two", "$58 · Sat 2 PM", "class", false),
            ]),
            vec![
                step("Placing order · gift wrap", "shopping", 1500.0),
                step("Paying with Amex ••1007", "payments", 1000.0),
                step("Card note: “Happy anniversary”", "email", 800.0),
            ],
            ResultKind::SoraGift,
            MissionStatus::NeedsYou,
            4,
            0.0,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn spawn_ready(
        &mut self,
        title: &str,
        sub: &str,
        icon: &'static str,
        steps: Vec<MissionStep>,
        options: Option<Vec<MissionOption>>,
        post: Vec<crate::model::StepSpec>,
        result_kind: ResultKind,
        status: MissionStatus,
        step_index: usize,
        elapsed_ms: f32,
    ) {
        let post = post
            .into_iter()
            .map(|step| MissionStep {
                text: step.text,
                node: step.node,
                dur_ms: step.dur_ms,
                state: StepState::Pending,
                at: None,
            })
            .collect::<Vec<_>>();
        let nodes = steps
            .iter()
            .chain(&post)
            .filter_map(|step| step.node)
            .collect();
        let id = self.next_mission;
        self.next_mission += 1;
        self.missions.push(Mission {
            id,
            title: title.into(),
            sub: sub.into(),
            icon,
            status,
            phase: MissionPhase::Pre,
            steps,
            post,
            step_index,
            elapsed_ms,
            options,
            picked: None,
            open: false,
            foreground: false,
            result_kind,
            result_text: None,
            started_at: "9:46 AM".into(),
            activity: MissionActivity::default(),
            nodes,
            flash_until_ms: 0.0,
            born_ms: -10_000.0,
            preview: None,
            taken: false,
        });
    }

    pub(super) fn announce_options(&mut self, mission_id: usize) {
        self.announced.push(mission_id);
        let prepared = self
            .missions
            .iter()
            .find(|mission| mission.id == mission_id)
            .map(|mission| {
                let labels = mission
                    .options
                    .as_ref()
                    .map(|options| {
                        options
                            .iter()
                            .map(|option| {
                                option
                                    .title
                                    .split(" · ")
                                    .next()
                                    .unwrap_or(&option.title)
                                    .to_owned()
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                (labels, mission.title.clone())
            });
        let Some((labels, title)) = prepared else {
            return;
        };
        let born = self.now_ms();
        let message_id = self.fresh_id();
        self.messages.push(ChatMessage {
            id: message_id,
            born_ms: born,
            kind: ChatKind::OptionsPrompt {
                mission_id,
                mission_title: title,
                option_labels: labels,
                selected: None,
            },
        });
        if self.demo {
            let at = self.now_ms() + 1600.0;
            self.cues
                .push_back(Cue::At(at, CueKind::User("pick-0".into())));
        }
    }

    pub(super) fn tick_cues(&mut self, now: f64) {
        while self.cues.front().is_some_and(|cue| match cue {
            Cue::At(at, _) => *at <= now,
        }) {
            let Some(Cue::At(_, kind)) = self.cues.pop_front() else {
                break;
            };
            match kind {
                CueKind::SetSid(clip, main, sub) => self.set_sid(clip, main, sub),
                CueKind::User(text) => {
                    self.listening = false;
                    if text == "pick-0" {
                        if let Some(id) = self
                            .missions
                            .iter()
                            .find(|mission| {
                                mission.foreground && mission.status == MissionStatus::NeedsYou
                            })
                            .map(|mission| mission.id)
                        {
                            self.choose_option(id, 0);
                        }
                    } else {
                        self.handle_input_from_cue(text);
                    }
                }
                CueKind::Sid {
                    tag,
                    order,
                    text,
                    bold,
                } => {
                    self.messages
                        .retain(|message| !matches!(message.kind, ChatKind::Typing));
                    self.push_sid(tag, order, text, bold);
                }
                CueKind::Typing(on) => {
                    self.messages
                        .retain(|message| !matches!(message.kind, ChatKind::Typing));
                    if on {
                        let id = self.fresh_id();
                        let born = self.now_ms();
                        self.messages.push(ChatMessage {
                            id,
                            born_ms: born,
                            kind: ChatKind::Typing,
                        });
                    }
                }
                CueKind::AnalyzeOpen => {
                    let id = self.fresh_id();
                    let born = self.now_ms();
                    self.messages.push(ChatMessage {
                        id,
                        born_ms: born,
                        kind: ChatKind::Analyze {
                            header: "Analyzing your message…".into(),
                            done: false,
                            rows: Vec::new(),
                        },
                    });
                }
                CueKind::AnalyzeRow(index) => self.push_analyze_row(index),
                CueKind::AnalyzeClose => {
                    if let Some(message) = self.messages.iter_mut().rev().find(|message| {
                        matches!(message.kind, ChatKind::Analyze { done: false, .. })
                    }) && let ChatKind::Analyze { header, done, .. } = &mut message.kind
                    {
                        *done = true;
                        *header = "Order detected → I’ll turn this into a mission".into();
                    }
                }
                CueKind::Ask => self.ask_next(),
                CueKind::Spawn => self.spawn_from_plan(),
            }
        }
    }

    pub(super) fn handle_input_from_cue(&mut self, text: String) {
        // Mic replies are already shown as the user line. Continue as a new order or chat.
        self.messages.pop();
        self.busy = false;
        self.handle_input_detached(text);
    }

    pub(super) fn handle_input_detached(&mut self, text: String) {
        self.push_user(text.clone());
        match logic::classify(&text) {
            Some(Classified::Order(info)) => {
                self.busy = true;
                self.demo = false;
                self.answers.clear();
                self.plan = Some(build_plan(info, self.friday_label.clone()));
                self.set_sid(
                    SidClip::Think,
                    "Analyzing".into(),
                    " · thinking it through".into(),
                );
                let at = self.now_ms();
                self.cues
                    .push_back(Cue::At(at + 300.0, CueKind::AnalyzeOpen));
                let rows = self.plan.as_ref().map(|plan| plan.rows.len()).unwrap_or(0);
                for index in 0..rows {
                    self.cues.push_back(Cue::At(
                        at + 700.0 + index as f64 * 500.0,
                        CueKind::AnalyzeRow(index),
                    ));
                }
                self.cues.push_back(Cue::At(
                    at + 800.0 + rows as f64 * 500.0,
                    CueKind::AnalyzeClose,
                ));
                self.cues
                    .push_back(Cue::At(at + 1100.0 + rows as f64 * 500.0, CueKind::Ask));
            }
            _ => {
                let reply = logic::chat_reply(&text, self.prefs.humor, self.chat_replies);
                self.push_sid(Some("Chat · no mission".into()), false, reply, None);
                self.set_sid(SidClip::Idle, "Idle".into(), " · ready when you are".into());
            }
        }
    }

    pub(super) fn push_analyze_row(&mut self, index: usize) {
        let Some(row) = self
            .plan
            .as_ref()
            .and_then(|plan| plan.rows.get(index))
            .cloned()
        else {
            return;
        };
        if row.key == "Recalled" {
            let nodes = self
                .plan
                .as_ref()
                .map(|plan| plan.recalled_nodes.clone())
                .unwrap_or_default();
            for id in nodes {
                self.mark_node_hot(NodeId::Demo(id), 2600.0);
                self.pulse(
                    PulseEndpoint::Node(NodeId::Demo(id)),
                    PulseEndpoint::Sid,
                    false,
                    1000.0,
                );
            }
        }
        if let Some(message) = self
            .messages
            .iter_mut()
            .rev()
            .find(|message| matches!(message.kind, ChatKind::Analyze { .. }))
            && let ChatKind::Analyze { rows, .. } = &mut message.kind
        {
            rows.push(row);
        }
    }

    pub(super) fn ask_next(&mut self) {
        let question = self
            .plan
            .as_ref()
            .and_then(|plan| plan.questions.get(self.answers.len()).cloned());
        let Some(question) = question else {
            self.spawn_from_plan();
            return;
        };
        self.set_sid(SidClip::Think, "Asking".into(), " · a few details".into());
        let id = self.fresh_id();
        let auto = if self.demo {
            question
                .auto
                .clone()
                .or_else(|| question.choices.first().cloned())
        } else {
            None
        };
        self.messages.push(ChatMessage {
            id,
            born_ms: self.now_ms(),
            kind: ChatKind::Question {
                num: question.num,
                prompt: question.prompt,
                choices: question.choices,
                selected: None,
                active: true,
                why: String::new(),
                cards: Vec::new(),
            },
        });
        let auto_at = auto.as_ref().map(|_| self.now_ms() + 1500.0);
        self.pending_question = Some(PendingQuestion {
            message_id: id,
            key: question.key,
            auto,
            auto_at,
        });
    }

    pub(super) fn spawn_from_plan(&mut self) {
        let spec = self
            .plan
            .as_ref()
            .map(|plan| plan.build_mission(&self.answers));
        let Some(spec) = spec else {
            self.busy = false;
            return;
        };
        let others = self.missions.len();
        let icon = spec.icon;
        let title = spec.title.clone();
        let sub = spec.sub.clone();
        let id = self.spawn_mission(spec, true, true);
        let born = self.now_ms();
        let message_id = self.fresh_id();
        self.messages.push(ChatMessage {
            id: message_id,
            born_ms: born,
            kind: ChatKind::MissionCard {
                mission_id: id,
                icon,
                title,
                sub,
                others_count: others,
            },
        });
        self.pulse(
            PulseEndpoint::Sid,
            PulseEndpoint::Mission(id),
            false,
            1000.0,
        );
        self.pending_question = None;
    }

    pub(super) fn tick_pops(&mut self, now: f64) {
        if now < self.next_pop_at {
            return;
        }
        let pops = live_pop_items();
        if self.pop_index >= pops.len() {
            self.next_pop_at = f64::MAX;
            return;
        }
        let mut item = pops[self.pop_index].clone();
        self.pop_index += 1;
        item.born_ms = now;
        let id = item.id;
        let title = item.title;
        self.today_items.insert(0, item);
        if !self.busy {
            self.set_sid(SidClip::Listen, "New".into(), format!(" · {title}"));
            self.cue_sid(1400.0, SidClip::Idle, "Idle", " · ready when you are");
        }
        self.pulse(
            PulseEndpoint::TodayItem(id),
            PulseEndpoint::Sid,
            false,
            1100.0,
        );
        self.next_pop_at = now + 16_000.0;
    }
}

fn done_step(text: &str, node: &'static str, at: &str) -> MissionStep {
    MissionStep {
        text: text.into(),
        node: Some(node),
        dur_ms: 1.0,
        state: StepState::Done,
        at: Some(at.into()),
    }
}

fn live_step(text: &str, node: &'static str, dur_ms: f32) -> MissionStep {
    MissionStep {
        text: text.into(),
        node: Some(node),
        dur_ms,
        state: StepState::Active,
        at: None,
    }
}

fn wait_step(text: &str, node: &'static str, dur_ms: f32) -> MissionStep {
    MissionStep {
        text: text.into(),
        node: Some(node),
        dur_ms,
        state: StepState::Pending,
        at: None,
    }
}
