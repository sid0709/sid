//! Full Agent (docs/full-agent-harness.md §12): a view of the window's missions as the harness keeps them. The window
//! hands in each mission's snapshot (`show_missions`), the profile's resources (`set_resource_catalog`) and the day
//! (`show_today`). The view draws them, with what `sid_harness::mission::board` says of them, and sends back what the
//! person did as a `LiveRequest`, in which an `Intent` goes to the mission it is for. Nothing here decides for the
//! agent: the view keeps only what is on screen (the mission picked, the panels open, a hover).

mod act;
mod day;
mod panel;
mod resources;

pub use act::LiveRequest;
pub(crate) use day::Day;
pub use day::{SettingsPage, TodayAction};
pub(crate) use panel::Panel;
pub use resources::ResourceInfo;
pub(crate) use resources::{Node, Shape, combined, nodes};

use std::{
    cell::Cell,
    collections::HashMap,
    path::PathBuf,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use gpui::{
    App, AppContext as _, Bounds, Context, Entity, Focusable as _, IntoElement, Pixels, Render,
    RenderImage, ScrollHandle, SharedString, Timer, Window,
};
use sid_harness::mission::{
    Ask, AskKind, AskState, MissionSnapshot,
    agenda::{Section, Source},
    board::{self, Card, Standing},
};

use crate::{profile::ProfileBadge, prompt::AgentPrompt, theme::SfTheme};

type BrowserOpener = Box<dyn Fn(&mut Window, &mut App)>;
type ProfileSource = Box<dyn Fn(&App) -> Option<ProfileBadge>>;

/// A window narrower than this has room for one side panel beside the board.
const ROOM_FOR_BOTH: f32 = 1180.0;
/// How long a note stays: a while, and longer for each letter of it, up to a limit.
const NOTE_MS: f64 = 3200.0;
const NOTE_LETTER_MS: f64 = 45.0;
const NOTE_MOST_MS: f64 = 12_000.0;
/// How often the view is drawn while only its slow motion goes on (Sid's breath, the drift of the ground).
const AMBIENT: Duration = Duration::from_millis(33);

/// A mission of the window, as the window hands it in.
pub struct LiveMission {
    /// The window's number for it, which a request names it by.
    pub key: u64,
    pub snapshot: MissionSnapshot,
    /// Its tab as its run last saw it.
    pub preview: Option<Arc<RenderImage>>,
}

/// A mission as the view draws it: the snapshot, and the card the harness makes of it.
pub(crate) struct Shown {
    pub key: u64,
    pub snapshot: MissionSnapshot,
    pub card: Card,
    pub preview: Option<Arc<RenderImage>>,
}

impl Shown {
    /// The first question for a detail still open, which has the card's own field.
    pub(crate) fn detail_ask(&self) -> Option<&Ask> {
        self.snapshot
            .asks
            .iter()
            .find(|ask| ask.state == AskState::Open && ask.kind.is_detail())
    }

    /// The person's first words to it.
    pub(crate) fn request(&self) -> Option<&str> {
        self.snapshot.lines.iter().find_map(|line| match line {
            sid_harness::mission::Line::Person { text } => Some(text.as_str()),
            _ => None,
        })
    }
}

pub struct AgentHome {
    started: Instant,
    pub(crate) dark: bool,
    /// Nothing moves by itself.
    pub(crate) calm: bool,
    /// The composer.
    pub(crate) prompt: Entity<AgentPrompt>,
    /// The field of the card of a question for a detail.
    pub(crate) detail: Entity<AgentPrompt>,
    /// The open question for a detail the field is for, and whether its answer is kept private.
    detail_for: Option<(u64, sid_harness::mission::AskId)>,
    pub(crate) private: bool,
    /// The question the composer's next words answer, after its card's row for the person's own words.
    answering: Option<(u64, sid_harness::mission::AskId)>,
    /// The window's missions, the newest first.
    pub(crate) missions: Vec<Shown>,
    /// The pictures runs made, by the file a mission's line names.
    pub(crate) pictures: HashMap<PathBuf, Arc<RenderImage>>,
    pub(crate) catalog: Vec<ResourceInfo>,
    pub(crate) day: Day,
    /// The mission the conversation shows: the one the person picked, or the one that began last; when that one
    /// leaves, the one Sid's own line is about.
    picked: Option<u64>,
    /// Sid's own line across the missions, as the harness says it.
    pub(crate) voice: board::Voice,
    /// The person asked for a new mission: the conversation is empty and the composer begins one.
    fresh: bool,
    pub(crate) left: Panel,
    pub(crate) right: Panel,
    /// The board is folded to one line.
    pub(crate) folded: bool,
    /// The resource under the pointer, by its place among the board's.
    pub(crate) hover_node: Option<usize>,
    pub(crate) hover_card: Option<u64>,
    /// The mission whose trail is open.
    pub(crate) trail: Option<u64>,
    pub(crate) note: Option<(SharedString, f64)>,
    /// The room the board had when it was last laid out.
    pub(crate) stage: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub(crate) chat_scroll: ScrollHandle,
    chat_mark: (Option<u64>, usize),
    /// A slow frame is on its way (`breathe`).
    ticking: bool,
    on_browser: Option<BrowserOpener>,
    profile: Option<ProfileSource>,
    on_profile_menu: Option<BrowserOpener>,
}

impl AgentHome {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let prompt = cx.new(|cx| AgentPrompt::new(cx, "Ask Sid anything, or give him a mission"));
        let detail = cx.new(|cx| AgentPrompt::new(cx, "Type it here"));
        let home = Self {
            started: Instant::now(),
            dark: false,
            calm: false,
            prompt,
            detail,
            detail_for: None,
            private: false,
            answering: None,
            missions: Vec::new(),
            pictures: HashMap::new(),
            catalog: Vec::new(),
            day: Day::default(),
            picked: None,
            voice: board::Voice::default(),
            fresh: false,
            left: Panel::new(),
            right: Panel::new(),
            folded: false,
            hover_node: None,
            hover_card: None,
            trail: None,
            note: None,
            stage: Rc::default(),
            chat_scroll: ScrollHandle::new(),
            chat_mark: (None, 0),
            ticking: false,
            on_browser: None,
            profile: None,
            on_profile_menu: None,
        };
        home.sync_prompt_colors(cx);
        home
    }

    pub fn on_show_browser(&mut self, switch: impl Fn(&mut Window, &mut App) + 'static) {
        self.on_browser = Some(Box::new(switch));
    }

    /// The profile the top bar shows, and what a click on it does.
    pub fn show_profile(
        &mut self,
        profile: impl Fn(&App) -> Option<ProfileBadge> + 'static,
        menu: impl Fn(&mut Window, &mut App) + 'static,
    ) {
        self.profile = Some(Box::new(profile));
        self.on_profile_menu = Some(Box::new(menu));
    }

    /// The window's missions, the newest first, and the pictures their runs made. A mission that was not there
    /// before is the one the person just began: the conversation shows it.
    pub fn show_missions(
        &mut self,
        missions: Vec<LiveMission>,
        pictures: HashMap<PathBuf, Arc<RenderImage>>,
        cx: &mut Context<Self>,
    ) {
        let arrived = missions
            .iter()
            .map(|mission| mission.key)
            .find(|key| !self.missions.iter().any(|known| known.key == *key));
        self.missions = missions
            .into_iter()
            .map(|mission| Shown {
                key: mission.key,
                card: board::card(&mission.snapshot),
                snapshot: mission.snapshot,
                preview: mission.preview,
            })
            .collect();
        self.pictures = pictures;
        if let Some(key) = arrived {
            self.picked = Some(key);
            self.fresh = false;
        }
        let names: Vec<String> = self
            .missions
            .iter()
            .map(|mission| mission.key.to_string())
            .collect();
        let snapshots = self.missions.iter().map(|mission| &mission.snapshot);
        self.voice = board::voice(names.iter().map(String::as_str).zip(snapshots));
        let known = |key: &u64| self.missions.iter().any(|mission| mission.key == *key);
        self.picked = self.picked.filter(known);
        self.trail = self.trail.filter(known);
        self.hover_card = self.hover_card.filter(known);
        // With none picked, the conversation shows the mission Sid's line is about (the harness's choice: one that
        // waits on the person first), else the newest. It stays there until the person picks another.
        if self.picked.is_none() {
            let spoken = self.voice.mission.as_deref();
            let first = self.missions.first().map(|mission| mission.key);
            self.picked = spoken.and_then(|key| key.parse().ok()).or(first);
        }
        cx.notify();
    }

    /// Brings a mission forward: its card opens and the conversation shows it.
    pub fn show_mission(&mut self, key: u64, cx: &mut Context<Self>) {
        if self.missions.iter().any(|mission| mission.key == key) {
            self.picked = Some(key);
            self.fresh = false;
            let now = self.now_ms();
            self.right.call(now);
            cx.notify();
        }
    }

    /// Says something to the person for a moment: why what they did was not done, or what was kept.
    pub fn say(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        let stay = (NOTE_MS + NOTE_LETTER_MS * text.chars().count() as f64).min(NOTE_MOST_MS);
        self.note = Some((text, self.now_ms() + stay));
        cx.notify();
    }

    /// A mission, or the next run of one, could not begin: the person is told why, and has their words back in
    /// the composer when nothing else is written there.
    pub fn could_not_begin(
        &mut self,
        words: String,
        why: impl Into<SharedString>,
        cx: &mut Context<Self>,
    ) {
        if self.prompt.read(cx).text().trim().is_empty() {
            self.prompt
                .update(cx, |prompt, cx| prompt.set_text(words, cx));
        }
        self.say(why, cx);
    }

    /// The composer takes the keys, unless the person is in the field of a question's card.
    pub fn focus_live_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.detail.read(cx).focus_handle(cx).is_focused(window) {
            self.focus_prompt(window, cx);
        }
    }

    pub(crate) fn now_ms(&self) -> f64 {
        self.started.elapsed().as_secs_f64() * 1000.0
    }

    pub(crate) fn theme(&self) -> SfTheme {
        SfTheme::get(self.dark)
    }

    pub(crate) fn profile(&self, cx: &App) -> Option<ProfileBadge> {
        self.profile.as_ref().and_then(|profile| profile(cx))
    }

    pub(crate) fn request_profile_menu(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(menu) = &self.on_profile_menu {
            menu(window, cx);
        }
    }

    pub(crate) fn request_browser_mode(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(switch) = &self.on_browser {
            switch(window, cx);
        }
    }

    pub(crate) fn focus_prompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.prompt.read(cx).focus_handle(cx));
        cx.notify();
    }

    fn sync_prompt_colors(&self, cx: &mut Context<Self>) {
        let theme = self.theme();
        for field in [&self.prompt, &self.detail] {
            field.update(cx, |field, _| {
                field.set_colors(theme.acc.into(), theme.ink3.into())
            });
        }
    }

    /// Only request live frames while the selected mission card is visible.
    pub fn preview_key(&self) -> Option<u64> {
        self.open_key().filter(|_| self.right.is_open())
    }

    /// The mission whose card is open: the one the conversation shows, which stays open while the person begins a
    /// new one.
    pub(crate) fn open_key(&self) -> Option<u64> {
        self.picked
    }

    /// The mission the conversation shows and the composer speaks to; none while the person begins a new one.
    pub(crate) fn shown_key(&self) -> Option<u64> {
        if self.fresh {
            return None;
        }
        self.picked
    }

    pub(crate) fn shown(&self) -> Option<&Shown> {
        let key = self.shown_key()?;
        self.missions.iter().find(|mission| mission.key == key)
    }

    pub(crate) fn is_fresh(&self) -> bool {
        self.fresh
    }

    /// The question the composer's words are for now, when a card sent the person there.
    pub(crate) fn answering_question(&self) -> Option<&str> {
        let (mission, ask) = self.answering.as_ref()?;
        let shown = self.shown().filter(|shown| shown.key == *mission)?;
        shown
            .snapshot
            .open_ask(ask)
            .map(|ask| ask.question.text.as_str())
    }

    /// Nothing was asked of Sid yet: the first state, with the board and the composer alone.
    pub(crate) fn quiet(&self) -> bool {
        self.missions.is_empty()
    }

    /// The missions whose resources the board lights: the one under the pointer, else those with a run going on
    /// and the one the conversation shows.
    pub(crate) fn in_view(&self) -> Vec<&Shown> {
        if let Some(key) = self.hover_card {
            return self
                .missions
                .iter()
                .filter(|mission| mission.key == key)
                .collect();
        }
        let shown = self.shown_key();
        self.missions
            .iter()
            .filter(|mission| mission.card.standing.is_live() || Some(mission.key) == shown)
            .collect()
    }

    /// What of the day waits on the person that no mission's card says already: a reminder that came, a scheduled
    /// run's request.
    pub(crate) fn day_needs(&self) -> usize {
        self.day
            .items
            .iter()
            .filter(|item| {
                item.section == Section::NeedsYou && !matches!(item.source, Source::Mission { .. })
            })
            .count()
    }

    /// Whether something moves now that is to be drawn at every frame: a panel that slides, the flow along the
    /// traces of a run at work.
    pub(crate) fn moving(&self) -> bool {
        if self.calm {
            return false;
        }
        let now = self.now_ms();
        let flows = self
            .missions
            .iter()
            .any(|mission| mission.card.standing == Standing::Working);
        self.left.sliding(now) || self.right.sliding(now) || flows
    }

    /// How far open a side panel is drawn, from 0 to 1: it slides, or is simply there when nothing is to move.
    pub(crate) fn panel_shown(&self, panel: &Panel) -> f32 {
        if self.calm {
            return if panel.is_open() { 1.0 } else { 0.0 };
        }
        panel.shown(self.now_ms())
    }

    /// Draws the view again in a moment, for what moves slowly by itself (Sid's breath, the drift of the ground)
    /// and for the note, which goes when its time is over. One such frame is on its way at a time.
    pub(crate) fn breathe(&mut self, cx: &mut Context<Self>) {
        if self.ticking || (self.calm && self.note.is_none()) {
            return;
        }
        self.ticking = true;
        cx.spawn(async move |home, cx| {
            Timer::after(AMBIENT).await;
            let _ = home.update(cx, |home, cx| {
                home.ticking = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Brings what follows from the state up to date before a frame is drawn: which panels are open, which question
    /// the detail field is for, where the conversation is scrolled, whether the note is over.
    pub(crate) fn settle(&mut self, width: f32, cx: &mut Context<Self>) {
        let now = self.now_ms();
        let (left, right) = (
            self.left.wants(self.day_needs() > 0),
            self.right.wants(!self.quiet()),
        );
        let (left, right) = if left && right && width < ROOM_FOR_BOTH {
            let left_last = self.left.asked_after(&self.right);
            (left_last, !left_last)
        } else {
            (left, right)
        };
        self.left.set(left, now);
        self.right.set(right, now);
        if self.note.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.note = None;
        }
        if let Some((mission, ask)) = &self.answering
            && !self.asks_still(*mission, ask)
        {
            self.answering = None;
        }
        let asked = self.shown().and_then(|mission| {
            let ask = mission.detail_ask()?;
            let private = matches!(ask.kind, AskKind::Detail { private: true, .. });
            Some(((mission.key, ask.id.clone()), private))
        });
        let field = asked.as_ref().map(|(field, _)| field.clone());
        if field != self.detail_for {
            self.detail_for = field;
            self.private = asked.is_some_and(|(_, private)| private);
            let private = self.private;
            self.detail.update(cx, |detail, cx| {
                detail.set_text("", cx);
                detail.set_masked(private, cx);
            });
        }
        let mark = (
            self.shown_key(),
            self.shown()
                .map_or(0, |mission| mission.snapshot.lines.len()),
        );
        if mark != self.chat_mark {
            self.chat_mark = mark;
            self.chat_scroll.scroll_to_bottom();
        }
    }
}

impl Render for AgentHome {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::view::render(self, window, cx)
    }
}
