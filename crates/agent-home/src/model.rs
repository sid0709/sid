use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui::{Bounds, Pixels};

use crate::data::ResultKind;

mod activity;
pub(crate) use activity::MissionActivity;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum SidClip {
    Intro,
    Idle,
    Listen,
    Think,
    Work,
    Present,
    Done,
    Humor,
}

impl SidClip {
    pub(crate) fn loops(self) -> bool {
        matches!(
            self,
            Self::Idle | Self::Listen | Self::Think | Self::Work | Self::Present
        )
    }

    pub(crate) fn all() -> [Self; 8] {
        [
            Self::Intro,
            Self::Idle,
            Self::Listen,
            Self::Think,
            Self::Work,
            Self::Present,
            Self::Done,
            Self::Humor,
        ]
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Prefs {
    pub humor: bool,
    pub calm: bool,
    pub dark: bool,
}

impl Prefs {
    pub(crate) fn new(dark: bool) -> Self {
        Self {
            humor: false,
            calm: false,
            dark,
        }
    }
}

#[derive(Clone)]
pub(crate) struct TodayItem {
    pub id: &'static str,
    pub group: &'static str,
    pub icon: &'static str,
    pub accent: bool,
    pub title: &'static str,
    pub sub: &'static str,
    pub meta: &'static str,
    pub countdown_min: Option<i32>,
    pub on_status: Option<&'static str>,
    pub handed: bool,
    pub born_ms: f64,
    pub mission: Option<MissionSpec>,
}

#[derive(Clone)]
pub(crate) struct StepSpec {
    pub text: String,
    pub node: Option<&'static str>,
    pub dur_ms: f32,
}

#[derive(Clone)]
pub(crate) struct MissionSpec {
    pub title: String,
    pub sub: String,
    pub icon: &'static str,
    pub steps: Vec<StepSpec>,
    pub options: Option<Vec<MissionOption>>,
    pub post: Vec<StepSpec>,
    pub result_kind: ResultKind,
}

#[derive(Clone)]
pub(crate) struct MissionOption {
    pub title: String,
    pub sub: String,
    pub img: Option<&'static str>,
    pub big: Option<String>,
    pub big_sub: Option<String>,
    pub best: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum StepState {
    Pending,
    Active,
    Done,
}

#[derive(Clone)]
pub(crate) struct MissionStep {
    pub text: String,
    pub node: Option<&'static str>,
    pub dur_ms: f32,
    pub state: StepState,
    pub at: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MissionStatus {
    Running,
    NeedsYou,
    Done,
    Stopped,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MissionPhase {
    Pre,
    Post,
}

pub(crate) struct Mission {
    pub id: usize,
    pub title: String,
    pub sub: String,
    pub icon: &'static str,
    pub status: MissionStatus,
    pub phase: MissionPhase,
    pub steps: Vec<MissionStep>,
    pub post: Vec<MissionStep>,
    pub step_index: usize,
    pub elapsed_ms: f32,
    pub options: Option<Vec<MissionOption>>,
    pub picked: Option<usize>,
    pub open: bool,
    pub foreground: bool,
    pub result_kind: ResultKind,
    pub result_text: Option<String>,
    pub started_at: String,
    pub activity: MissionActivity,
    pub nodes: Vec<&'static str>,
    pub flash_until_ms: f64,
    pub born_ms: f64,
    /// The live mission's tab as its run saw it at its last look.
    pub preview: Option<std::sync::Arc<gpui::RenderImage>>,
    /// The person took the live mission's tab over; its run waits until they give it back.
    pub taken: bool,
}

impl Mission {
    pub(crate) fn active_steps(&self) -> &[MissionStep] {
        match self.phase {
            MissionPhase::Pre => &self.steps,
            MissionPhase::Post => &self.post,
        }
    }

    pub(crate) fn active_steps_mut(&mut self) -> &mut [MissionStep] {
        match self.phase {
            MissionPhase::Pre => &mut self.steps,
            MissionPhase::Post => &mut self.post,
        }
    }

    pub(crate) fn progress(&self) -> f32 {
        let arr = self.active_steps();
        if arr.is_empty() {
            return 1.0;
        }
        let frac = arr
            .get(self.step_index)
            .map(|s| (self.elapsed_ms / s.dur_ms.max(1.0)).clamp(0.0, 1.0))
            .unwrap_or(0.0);
        ((self.step_index as f32 + frac) / arr.len() as f32).clamp(0.0, 1.0)
    }

    pub(crate) fn chat_progress(&self) -> f32 {
        match self.status {
            MissionStatus::Done => 1.0,
            _ => match self.phase {
                MissionPhase::Pre => self.progress() * 0.7,
                MissionPhase::Post => 0.7 + self.progress() * 0.3,
            },
        }
    }
}

#[derive(Clone)]
pub(crate) struct AnalyzeRow {
    pub key: &'static str,
    pub value: AnalyzeValue,
}

#[derive(Clone)]
pub(crate) enum AnalyzeValue {
    Plain(String),
    BoldLead { bold: String, rest: String },
    Memories(Vec<(&'static str, &'static str)>),
}

#[derive(Clone)]
pub(crate) struct QuestionSpec {
    pub num: &'static str,
    pub prompt: String,
    pub choices: Vec<String>,
    pub key: &'static str,
    pub auto: Option<String>,
}

pub(crate) struct ChatMessage {
    pub id: usize,
    pub born_ms: f64,
    pub kind: ChatKind,
}

pub(crate) enum ChatKind {
    User(String),
    Picture(std::sync::Arc<gpui::RenderImage>, std::path::PathBuf),
    SidText {
        tag: Option<String>,
        is_order: bool,
        text: String,
        bold_highlight: Option<String>,
    },
    Typing,
    Analyze {
        header: String,
        done: bool,
        rows: Vec<AnalyzeRow>,
    },
    Question {
        num: &'static str,
        prompt: String,
        choices: Vec<String>,
        selected: Option<String>,
        active: bool,
        /// Why the run asks, or why it recommends the answer it does.
        why: String,
        /// A question that offers answers is drawn as a card of them (`cards.rs`), not as chips.
        cards: Vec<crate::CardChoice>,
    },
    OptionsPrompt {
        mission_id: usize,
        mission_title: String,
        option_labels: Vec<String>,
        selected: Option<usize>,
    },
    MissionCard {
        mission_id: usize,
        icon: &'static str,
        title: String,
        sub: String,
        others_count: usize,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum NodeId {
    Demo(&'static str),
    Live(usize),
}

impl NodeId {
    pub(crate) fn demo(self) -> Option<&'static str> {
        match self {
            Self::Demo(id) => Some(id),
            Self::Live(_) => None,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct NodeRuntime {
    pub id: NodeId,
    pub is_skill: bool,
    pub angle_deg: f32,
    pub phase: f32,
    pub hot_until_ms: f64,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct AmbientDot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub r: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct FlowParticle {
    pub mem_id: &'static str,
    pub skill_id: &'static str,
    pub start_ms: f64,
}

#[derive(Clone, Copy)]
pub(crate) enum PulseEndpoint {
    Sid,
    Node(NodeId),
    TodayItem(&'static str),
    Mission(usize),
}

#[derive(Clone, Copy)]
pub(crate) struct Pulse {
    pub from: PulseEndpoint,
    pub to: PulseEndpoint,
    pub via_sid: bool,
    pub start_ms: f64,
    pub dur_ms: f64,
    pub width: f32,
}

/// Live window-space bounding boxes updated on every frame's prepaint so
/// neural links and comet pulses land on exact pixel coordinates.
#[derive(Default)]
pub(crate) struct LiveRects {
    pub stage: Option<Bounds<Pixels>>,
    pub hero: Option<Bounds<Pixels>>,
    pub portal: Option<Bounds<Pixels>>,
    pub today_col: Option<Bounds<Pixels>>,
    pub missions_col: Option<Bounds<Pixels>>,
    pub today_items: HashMap<&'static str, Bounds<Pixels>>,
    pub mission_lanes: HashMap<usize, Bounds<Pixels>>,
}

pub(crate) type SharedRects = Rc<RefCell<LiveRects>>;

pub(crate) fn pt_of_endpoint(
    ep: PulseEndpoint,
    rects: &LiveRects,
    nodes: &[NodeRuntime],
) -> (f32, f32) {
    let sid_center = rects
        .portal
        .map(|b| {
            (
                (b.origin.x + b.size.width * 0.5).to_f64() as f32,
                (b.origin.y + b.size.height * 0.5).to_f64() as f32,
            )
        })
        .unwrap_or((640.0, 240.0));

    match ep {
        PulseEndpoint::Sid => sid_center,
        PulseEndpoint::Node(id) => {
            if let (Some(hero), Some(n)) = (rects.hero, nodes.iter().find(|n| n.id == id)) {
                (
                    hero.origin.x.to_f64() as f32 + n.x,
                    hero.origin.y.to_f64() as f32 + n.y,
                )
            } else {
                sid_center
            }
        }
        PulseEndpoint::TodayItem(id) => {
            if let Some(r) = rects.today_items.get(id) {
                let mut y =
                    r.origin.y.to_f64() as f32 + (r.size.height.to_f64() as f32 * 0.5).min(26.0);
                if let Some(col) = rects.today_col {
                    let top = col.origin.y.to_f64() as f32 + 60.0;
                    let bot = (col.origin.y + col.size.height).to_f64() as f32 - 20.0;
                    y = y.clamp(top, bot.max(top));
                }
                ((r.origin.x + r.size.width).to_f64() as f32 - 8.0, y)
            } else {
                sid_center
            }
        }
        PulseEndpoint::Mission(id) => {
            if let Some(r) = rects.mission_lanes.get(&id) {
                let mut y =
                    r.origin.y.to_f64() as f32 + (r.size.height.to_f64() as f32 * 0.5).min(26.0);
                if let Some(col) = rects.missions_col {
                    let top = col.origin.y.to_f64() as f32 + 60.0;
                    let bot = (col.origin.y + col.size.height).to_f64() as f32 - 20.0;
                    y = y.clamp(top, bot.max(top));
                }
                (r.origin.x.to_f64() as f32 + 6.0, y)
            } else {
                sid_center
            }
        }
    }
}
