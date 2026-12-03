mod live;
mod view;

pub use live::{LiveQuestion, LiveQuestionKind, LiveRequest};

use std::{
    collections::{HashMap, VecDeque},
    time::Instant,
};

use gpui::{App, AppContext as _, Context, Entity, Focusable as _, ScrollHandle, Window};

use crate::{
    assets::{decode_clip, decode_clip_first_frame},
    data::{self, MEMORIES, ResultKind, SKILLS, live_pop_items, step},
    hero,
    logic::{self, Classified, OrderPlan, START_MINUTES, build_plan, today_and_friday_labels},
    model::*,
    prompt::AgentPrompt,
    theme::SfTheme,
};

pub(crate) const COMPACT_MAX_WIDTH: f32 = 960.0;

pub(crate) fn side_width(width: f32) -> f32 {
    (width * 0.265).clamp(232.0, 360.0)
}

pub struct AgentHome {
    started: Instant,
    last_tick: f64,
    pub(crate) prefs: Prefs,
    pub(crate) prompt: Entity<AgentPrompt>,
    pub(crate) rects: SharedRects,
    pub(crate) chat_scroll: ScrollHandle,
    pub(crate) missions_scroll: ScrollHandle,
    pub(crate) today_items: Vec<TodayItem>,
    pub(crate) today_date: String,
    friday_label: String,
    pub(crate) messages: Vec<ChatMessage>,
    pub(crate) missions: Vec<Mission>,
    pub(crate) nodes: Vec<NodeRuntime>,
    pub(crate) sid_clip: SidClip,
    pub(crate) clip_changed_ms: f64,
    label_main: String,
    label_sub: String,
    clips: Vec<(SidClip, std::sync::Arc<gpui::RenderImage>)>,
    pub(crate) listening: bool,
    pub(crate) busy: bool,
    pub(crate) hovered_node: Option<&'static str>,
    pinned_tip_until: f64,
    pending_question: Option<PendingQuestion>,
    plan: Option<OrderPlan>,
    answers: HashMap<&'static str, String>,
    demo: bool,
    cues: VecDeque<Cue>,
    next_id: usize,
    next_mission: usize,
    pop_index: usize,
    next_pop_at: f64,
    ambient: Vec<AmbientDot>,
    flows: Vec<FlowParticle>,
    pulses: Vec<Pulse>,
    hero_cx: f32,
    hero_cy: f32,
    rng: u32,
    chat_replies: usize,
    announced: Vec<usize>,
    on_browser: Option<Box<dyn Fn(&mut Window, &mut App)>>,
    scrolled_messages: usize,
    compact_pane: view::Pane,
    live: Option<live::Live>,
    demo_view: Option<Entity<Self>>,
    demo_parent: Option<gpui::WeakEntity<Self>>,
}

struct PendingQuestion {
    message_id: usize,
    key: &'static str,
    auto: Option<String>,
    auto_at: Option<f64>,
}

enum Cue {
    At(f64, CueKind),
}

enum CueKind {
    SetSid(SidClip, String, String),
    User(String),
    Sid {
        tag: Option<String>,
        order: bool,
        text: String,
        bold: Option<String>,
    },
    Typing(bool),
    AnalyzeOpen,
    AnalyzeRow(usize),
    AnalyzeClose,
    Ask,
    Spawn,
    Unbusy,
}

impl AgentHome {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self::build(None, cx)
    }

    fn build(demo_parent: Option<gpui::WeakEntity<Self>>, cx: &mut Context<Self>) -> Self {
        let demo = demo_parent.is_some();
        let (today_date, friday_label) = today_and_friday_labels();
        let prompt = cx.new(|cx| AgentPrompt::new(cx, "Ask Sid anything — or give him an order…"));
        let mut home = Self {
            started: Instant::now(),
            last_tick: 0.0,
            prefs: Prefs::new(false),
            prompt,
            rects: SharedRects::default(),
            chat_scroll: ScrollHandle::new(),
            missions_scroll: ScrollHandle::new(),
            today_items: if demo {
                data::initial_today_items()
            } else {
                Vec::new()
            },
            today_date,
            friday_label,
            messages: Vec::new(),
            missions: Vec::new(),
            nodes: Vec::new(),
            sid_clip: SidClip::Intro,
            clip_changed_ms: 0.0,
            label_main: "Hi, I'm Sid".into(),
            label_sub: String::new(),
            clips: Vec::new(),
            listening: false,
            busy: false,
            hovered_node: None,
            pinned_tip_until: 0.0,
            pending_question: None,
            plan: None,
            answers: HashMap::new(),
            demo: false,
            cues: VecDeque::new(),
            next_id: 1,
            next_mission: 1,
            pop_index: 0,
            next_pop_at: 7000.0,
            ambient: Vec::new(),
            flows: Vec::new(),
            pulses: Vec::new(),
            hero_cx: 300.0,
            hero_cy: hero::PORTAL_CENTER_Y,
            rng: 0x51d0_5eed,
            chat_replies: 0,
            announced: Vec::new(),
            on_browser: None,
            scrolled_messages: 0,
            compact_pane: view::Pane::Chat,
            live: if demo {
                None
            } else {
                Some(live::Live::default())
            },
            demo_view: None,
            demo_parent,
        };
        if demo {
            home.seed_nodes();
            home.seed_missions();
        }
        home.push_sid(
            Some("Sid".into()),
            false,
            if demo {
                "Good morning, Andrew. Three missions are already moving — the gift for Sora needs your pick. Tell me anything, or tap Run demo."
            } else {
                "Ask me a question or give me a browser mission."
            }.into(),
            None,
        );
        home.cues.push_back(Cue::At(
            4200.0,
            CueKind::SetSid(SidClip::Idle, "Idle".into(), " · ready when you are".into()),
        ));
        home.load_clips(cx);
        home.sync_prompt_colors(cx);
        home
    }

    pub fn on_show_browser(&mut self, switch: impl Fn(&mut Window, &mut App) + 'static) {
        self.on_browser = Some(Box::new(switch));
    }

    pub(crate) fn now_ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }

    pub(crate) fn now_minutes(&self) -> f64 {
        if self.showing_demo() {
            START_MINUTES + self.now_ms() / 60_000.0
        } else {
            let now = time::OffsetDateTime::now_local()
                .unwrap_or_else(|_| time::OffsetDateTime::now_utc());
            f64::from(now.hour()) * 60.0 + f64::from(now.minute())
        }
    }

    pub(crate) fn showing_demo(&self) -> bool {
        self.demo_parent.is_some()
    }

    pub(crate) fn toggle_demo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(parent) = &self.demo_parent {
            let _ = parent.update(cx, |home, cx| {
                home.demo_view = None;
                home.focus_prompt(window, cx);
            });
        } else {
            let parent = cx.weak_entity();
            let prefs = self.prefs;
            let demo = cx.new(|cx| {
                let mut home = Self::build(Some(parent), cx);
                home.prefs = prefs;
                home.sync_prompt_colors(cx);
                home
            });
            demo.update(cx, |home, cx| home.focus_prompt(window, cx));
            self.demo_view = Some(demo);
            cx.notify();
        }
    }

    pub(crate) fn has_browser_switch(&self) -> bool {
        self.on_browser.is_some() || self.showing_demo()
    }

    pub(crate) fn answering(&self) -> bool {
        self.pending_question.is_some() || self.live_answering()
    }

    pub(crate) fn current_state_label(&self) -> (String, String) {
        (self.label_main.clone(), self.label_sub.clone())
    }

    pub(crate) fn active_sid_frame(&self) -> Option<(std::sync::Arc<gpui::RenderImage>, usize)> {
        let (clip, image) = self
            .clips
            .iter()
            .find(|(clip, _)| *clip == self.sid_clip)
            .or_else(|| self.clips.first())?;
        let count = image.frame_count().max(1);
        let elapsed = (self.now_ms() - self.clip_changed_ms).max(0.0);
        let index = (elapsed / 67.0) as usize;
        let index = if clip.loops() {
            index % count
        } else {
            index.min(count - 1)
        };
        Some((image.clone(), index))
    }

    pub(crate) fn focus_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.prompt.read(cx).focus_handle(cx));
        cx.notify();
    }

    pub fn focus_live_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.demo_view.is_none() {
            self.focus_prompt(window, cx);
        }
    }

    pub(crate) fn submit_or_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.prompt.read(cx).text().trim().to_owned();
        if text.is_empty() {
            self.focus_prompt(window, cx);
            if self.live_running() {
                return;
            }
            self.set_sid(SidClip::Listen, "Yes?".into(), " · I’m listening".into());
            self.cue_sid(1600.0, SidClip::Idle, "Idle", " · ready when you are");
            return;
        }
        self.prompt.update(cx, |prompt, cx| prompt.set_text("", cx));
        self.handle_input(text, false, window, cx);
    }

    pub(crate) fn trigger_mic(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.showing_demo() {
            self.focus_prompt(window, cx);
            self.push_sid(None, false, "Type your request in the prompt.".into(), None);
            return;
        }
        if self.busy && self.pending_question.is_none() {
            return;
        }
        self.listening = true;
        self.set_sid(SidClip::Listen, "Listening".into(), "…".into());
        let text = if self.chat_replies == 0 && self.missions.iter().all(|m| !m.foreground) {
            "Book dinner for 2 this Friday near Gangnam under $100".to_owned()
        } else {
            "Remind me to call Mom at 7".to_owned()
        };
        self.cues
            .push_back(Cue::At(self.now_ms() + 1800.0, CueKind::User(text)));
        window.request_animation_frame();
        cx.notify();
    }

    pub(crate) fn request_browser_mode(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(switch) = &self.on_browser {
            switch(window, cx);
        } else if let Some(parent) = &self.demo_parent {
            let _ = parent.update(cx, |home, cx| home.request_browser_mode(window, cx));
        }
    }

    pub(crate) fn toggle_humor(&mut self, cx: &mut Context<Self>) {
        self.prefs.humor = !self.prefs.humor;
        if self.prefs.humor {
            self.set_sid(SidClip::Humor, "Being Sid".into(), " · obviously".into());
            self.push_sid(
                Some("Humor on".into()),
                false,
                "Hey, I'm Sid. I'll make you another Sid.".into(),
                None,
            );
        }
        cx.notify();
    }

    pub(crate) fn toggle_sound(&mut self, cx: &mut Context<Self>) {
        self.prefs.sound = !self.prefs.sound;
        cx.notify();
    }

    pub(crate) fn toggle_calm(&mut self, cx: &mut Context<Self>) {
        self.prefs.calm = !self.prefs.calm;
        cx.notify();
    }

    pub(crate) fn toggle_dark(&mut self, cx: &mut Context<Self>) {
        self.prefs.dark = !self.prefs.dark;
        self.sync_prompt_colors(cx);
        cx.notify();
    }

    pub(crate) fn set_hovered_node(&mut self, id: Option<&'static str>, cx: &mut Context<Self>) {
        self.hovered_node = id;
        if id.is_some() {
            self.pinned_tip_until = 0.0;
        }
        cx.notify();
    }

    pub(crate) fn pin_node_tooltip(&mut self, id: &'static str, cx: &mut Context<Self>) {
        let until = self.now_ms() + 2600.0;
        self.hovered_node = Some(id);
        self.pinned_tip_until = until;
        cx.notify();
    }

    pub(crate) fn mark_node_hot(&mut self, id: &'static str, ms: f64) {
        let until = self.now_ms() + ms;
        if let Some(node) = self.nodes.iter_mut().find(|node| node.id == id) {
            node.hot_until_ms = until;
        }
    }

    pub(crate) fn hand_off_today(&mut self, id: &'static str, cx: &mut Context<Self>) {
        if self.live_running() {
            return;
        }
        let Some(index) = self.today_items.iter().position(|item| item.id == id) else {
            return;
        };
        if self.today_items[index].handed || self.today_items[index].mission.is_none() {
            return;
        }
        let spec = self.today_items[index].mission.clone().unwrap();
        let title = spec.title.clone();
        self.today_items[index].handed = true;
        let mission_id = self.spawn_mission(spec, false, false);
        self.pulse(
            PulseEndpoint::TodayItem(id),
            PulseEndpoint::Sid,
            false,
            900.0,
        );
        self.pulse(
            PulseEndpoint::Sid,
            PulseEndpoint::Mission(mission_id),
            false,
            900.0,
        );
        if !self.busy {
            self.set_sid(SidClip::Work, "Working".into(), format!(" · {title}"));
        }
        self.push_sid(Some("Sid".into()), false, format!("On it. {title}."), None);
        cx.notify();
    }

    pub(crate) fn run_demo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.handle_input(
            "Book dinner for 2 this Friday near Gangnam under $100".into(),
            true,
            window,
            cx,
        );
    }

    pub(crate) fn handle_input(
        &mut self,
        text: String,
        demo: bool,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = text.trim().to_owned();
        if text.is_empty() {
            return;
        }
        self.listening = false;
        if let Some(pending) = self.pending_question.as_ref() {
            let key = pending.key;
            let message_id = pending.message_id;
            self.finish_question(message_id, key, text);
            cx.notify();
            return;
        }
        if !demo && self.live.is_some() && (!self.busy || self.live_running()) {
            self.submit_live(text, cx);
            return;
        }
        if self.busy {
            self.push_user(text);
            self.push_sid(
                Some("Chat · no mission".into()),
                false,
                "One sec — finishing the current question first.".into(),
                None,
            );
            cx.notify();
            return;
        }
        self.push_user(text.clone());
        match logic::classify(&text) {
            Some(Classified::Chat) | None => {
                self.chat_replies += 1;
                let reply = logic::chat_reply(&text, self.prefs.humor, self.chat_replies);
                self.set_sid(SidClip::Think, "Thinking".into(), " · just a chat".into());
                let at = self.now_ms();
                self.cues
                    .push_back(Cue::At(at + 700.0, CueKind::Typing(true)));
                self.cues.push_back(Cue::At(
                    at + 1400.0,
                    CueKind::Sid {
                        tag: Some("Chat · no mission".into()),
                        order: false,
                        text: reply,
                        bold: None,
                    },
                ));
                self.cues
                    .push_back(Cue::At(at + 1400.0, CueKind::Typing(false)));
                self.cues.push_back(Cue::At(
                    at + 1600.0,
                    CueKind::SetSid(
                        if self.prefs.humor {
                            SidClip::Humor
                        } else {
                            SidClip::Idle
                        },
                        "Idle".into(),
                        " · ready when you are".into(),
                    ),
                ));
            }
            Some(Classified::Order(info)) => {
                self.busy = true;
                self.demo = demo;
                self.answers.clear();
                let plan = build_plan(info, self.friday_label.clone());
                self.plan = Some(plan);
                self.set_sid(
                    SidClip::Think,
                    "Analyzing".into(),
                    " · thinking it through".into(),
                );
                let at = self.now_ms();
                self.cues
                    .push_back(Cue::At(at + 400.0, CueKind::AnalyzeOpen));
                let rows = self.plan.as_ref().map(|plan| plan.rows.len()).unwrap_or(0);
                for index in 0..rows {
                    self.cues.push_back(Cue::At(
                        at + 900.0 + index as f64 * 650.0,
                        CueKind::AnalyzeRow(index),
                    ));
                }
                let after = at + 1000.0 + rows as f64 * 650.0;
                self.cues.push_back(Cue::At(after, CueKind::AnalyzeClose));
                self.cues.push_back(Cue::At(
                    after + 400.0,
                    CueKind::Sid {
                        tag: Some("Order · clarifying".into()),
                        order: true,
                        text: format!(
                            "Got it — {} A few quick questions so I get it right.",
                            self.plan
                                .as_ref()
                                .map(|plan| plan.ack.clone())
                                .unwrap_or_default()
                        ),
                        bold: None,
                    },
                ));
                self.cues.push_back(Cue::At(after + 800.0, CueKind::Ask));
            }
        }
        cx.notify();
    }

    pub(crate) fn answer_question(
        &mut self,
        message_id: usize,
        choice: String,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.answer_live(message_id, choice.clone(), cx) {
            return;
        }
        let Some(pending) = self.pending_question.as_ref() else {
            return;
        };
        if pending.message_id != message_id {
            return;
        }
        let key = pending.key;
        let message_id = pending.message_id;
        self.finish_question(message_id, key, choice);
        cx.notify();
    }

    pub(crate) fn pick_mission_option(
        &mut self,
        mission_id: usize,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        self.choose_option(mission_id, index);
        cx.notify();
    }

    fn choose_option(&mut self, mission_id: usize, index: usize) {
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

    fn load_clips(&self, cx: &mut Context<Self>) {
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

    fn sync_prompt_colors(&self, cx: &mut Context<Self>) {
        let theme = SfTheme::get(self.prefs.dark);
        self.prompt.update(cx, |prompt, cx| {
            prompt.set_colors(theme.acc.into(), theme.ink3.into());
            cx.notify();
        });
    }

    fn seed_nodes(&mut self) {
        let count = MEMORIES.len() + SKILLS.len();
        let phases = (0..count)
            .map(|_| self.rand_unit() * 6.28)
            .collect::<Vec<_>>();
        let mut nodes = Vec::with_capacity(count);
        for (index, memory) in MEMORIES.iter().enumerate() {
            nodes.push(NodeRuntime {
                id: memory.id,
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
                id: skill.id,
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

    fn seed_missions(&mut self) {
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

    fn spawn_ready(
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
            nodes,
            flash_until_ms: 0.0,
            born_ms: -10_000.0,
        });
    }

    fn spawn_mission(&mut self, spec: MissionSpec, foreground: bool, open: bool) -> usize {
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
                nodes,
                flash_until_ms: 0.0,
                born_ms: self.now_ms(),
            },
        );
        self.set_sid(SidClip::Work, "Working".into(), format!(" · {title}"));
        id
    }

    fn finish_question(&mut self, message_id: usize, key: &'static str, choice: String) {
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

    fn finish_mission(&mut self, mission_id: usize) {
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

    fn tick(&mut self) {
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

    fn tick_missions(&mut self, dt: f32, now: f64) {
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
            self.mark_node_hot(node, 1800.0);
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

    fn announce_options(&mut self, mission_id: usize) {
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

    fn tick_cues(&mut self, now: f64) {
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
                CueKind::Unbusy => {
                    self.busy = false;
                    self.demo = false;
                }
            }
        }
    }

    fn handle_input_from_cue(&mut self, text: String) {
        // Mic replies are already shown as the user line. Continue as a new order or chat.
        self.messages.pop();
        self.busy = false;
        self.handle_input_detached(text);
    }

    fn handle_input_detached(&mut self, text: String) {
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

    fn push_analyze_row(&mut self, index: usize) {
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
                self.mark_node_hot(id, 2600.0);
                self.pulse(PulseEndpoint::Node(id), PulseEndpoint::Sid, false, 1000.0);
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

    fn ask_next(&mut self) {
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

    fn spawn_from_plan(&mut self) {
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

    fn tick_pops(&mut self, now: f64) {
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

    fn tick_flows(&mut self, now: f64) {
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

    fn set_sid(&mut self, clip: SidClip, main: String, sub: String) {
        let now = self.now_ms();
        if self.sid_clip != clip {
            self.sid_clip = clip;
            self.clip_changed_ms = now;
        }
        self.label_main = main;
        self.label_sub = sub;
    }

    fn cue_sid(&mut self, delay: f64, clip: SidClip, main: &str, sub: &str) {
        let at = self.now_ms() + delay;
        self.cues
            .push_back(Cue::At(at, CueKind::SetSid(clip, main.into(), sub.into())));
    }

    fn push_user(&mut self, text: String) {
        let id = self.fresh_id();
        let born = self.now_ms();
        self.messages.push(ChatMessage {
            id,
            born_ms: born,
            kind: ChatKind::User(text),
        });
    }

    fn push_sid(&mut self, tag: Option<String>, order: bool, text: String, bold: Option<String>) {
        let id = self.fresh_id();
        let born = self.now_ms();
        self.messages.push(ChatMessage {
            id,
            born_ms: born,
            kind: ChatKind::SidText {
                tag,
                is_order: order,
                text,
                bold_highlight: bold,
            },
        });
    }

    fn pulse(&mut self, from: PulseEndpoint, to: PulseEndpoint, via_sid: bool, dur_ms: f64) {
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

    fn fresh_id(&mut self) -> usize {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn rand_unit(&mut self) -> f32 {
        self.rng = self.rng.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.rng >> 8) as f32 / 16_777_216.0
    }

    fn layout(&mut self, hero_w: f32, compact: bool) {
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
