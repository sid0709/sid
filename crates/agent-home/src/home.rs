mod animation;
mod demo;
mod input;
mod live;
mod mission;
mod nodes;
pub(crate) mod resources;
mod today;
mod view;

pub use live::{LiveQuestion, LiveQuestionKind, LiveRequest};
pub use resources::ResourceInfo;
pub(crate) use resources::{resource_kind, resource_status};
pub(crate) use today::Day;
pub use today::{SettingsPage, TodayAction};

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
    profile::ProfileBadge,
    prompt::AgentPrompt,
    theme::SfTheme,
};

/// Opens the browser from the Full Agent home.
type BrowserOpener = Box<dyn Fn(&mut Window, &mut App)>;

/// Says what the window's profile is now.
type ProfileSource = Box<dyn Fn(&App) -> Option<ProfileBadge>>;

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
    pub(crate) hovered_node: Option<NodeId>,
    pub(crate) resources: Vec<resources::LiveResource>,
    pub(crate) resource_links: Vec<(NodeId, NodeId)>,
    has_live_plan: bool,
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
    on_browser: Option<BrowserOpener>,
    profile: Option<ProfileSource>,
    on_profile_menu: Option<BrowserOpener>,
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
            resources: Vec::new(),
            resource_links: Vec::new(),
            has_live_plan: false,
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
            profile: None,
            on_profile_menu: None,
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

    /// Shows the window's profile at the end of the top bar. `profile` says what it is now and is
    /// read on every frame, so that a new name or picture shows at once; `menu` opens its menu.
    pub fn show_profile(
        &mut self,
        profile: impl Fn(&App) -> Option<ProfileBadge> + 'static,
        menu: impl Fn(&mut Window, &mut App) + 'static,
    ) {
        self.profile = Some(Box::new(profile));
        self.on_profile_menu = Some(Box::new(menu));
    }

    /// The window's profile. The demo shows its parent's.
    pub(crate) fn profile(&self, cx: &App) -> Option<ProfileBadge> {
        if let Some(profile) = &self.profile {
            return profile(cx);
        }
        self.demo_parent.as_ref()?.upgrade()?.read(cx).profile(cx)
    }

    pub(crate) fn request_profile_menu(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(menu) = &self.on_profile_menu {
            menu(window, cx);
        } else if let Some(parent) = &self.demo_parent {
            let _ = parent.update(cx, |home, cx| home.request_profile_menu(window, cx));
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

    pub(crate) fn toggle_calm(&mut self, cx: &mut Context<Self>) {
        self.prefs.calm = !self.prefs.calm;
        cx.notify();
    }

    pub(crate) fn toggle_dark(&mut self, cx: &mut Context<Self>) {
        self.prefs.dark = !self.prefs.dark;
        self.sync_prompt_colors(cx);
        cx.notify();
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
}
