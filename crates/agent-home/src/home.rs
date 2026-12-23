//! Full Agent (docs/full-agent-harness.md): a view of the window's missions as the harness keeps them. The window
//! hands in each mission's snapshot (`show_missions`), the profile's resources (`set_resource_catalog`) and the day
//! (`show_today`). The view draws them, with what `sid_harness::mission::board` says of them, and sends back what the
//! person did as a `LiveRequest`, in which an `Intent` goes to the mission it is for. Nothing here decides for the
//! agent: the view keeps only what is on screen (the mission picked, the panels open, a hover).

mod act;
mod day;
mod files;
mod motion;
mod resources;

pub use act::LiveRequest;
pub(crate) use day::Day;
pub use day::{SettingsPage, TodayAction};
pub use resources::ResourceInfo;
pub(crate) use resources::{Node, Shape, combined, nodes};

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
    time::Instant,
};

use gpui::{
    App, AppContext as _, Context, Entity, Focusable as _, IntoElement, MouseDownEvent, Render,
    RenderImage, ScrollHandle, SharedString, Window,
};
use sid_harness::mission::{
    Ask, AskKind, AskState, MissionSnapshot,
    board::{self, Card},
};

use crate::{
    files::Tray,
    profile::ProfileBadge,
    prompt::AgentPrompt,
    theme::SfTheme,
    view::{
        Participation,
        pointer::{Glide, Pointer},
    },
};

type BrowserOpener = Box<dyn Fn(&mut Window, &mut App)>;
type ProfileSource = Box<dyn Fn(&App) -> Option<ProfileBadge>>;
type WindowPress = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// How long a note stays: a while, and longer for each letter of it, up to a limit.
const NOTE_MS: f64 = 3200.0;
const NOTE_LETTER_MS: f64 = 45.0;
const NOTE_MOST_MS: f64 = 12_000.0;

/// A mission of the window, as the window hands it in.
pub struct LiveMission {
    /// The window's number for it, which a request names it by.
    pub key: u64,
    pub snapshot: MissionSnapshot,
    /// Its tab as its run last saw it, small, for its card in the dock.
    pub preview: Option<Arc<RenderImage>>,
    /// The same, as large as the page in the middle of the screen needs.
    pub page: Option<Arc<RenderImage>>,
    /// How large the page the pictures show is, in its CSS pixels, where the cursor's place is counted.
    pub page_css: Option<(f32, f32)>,
    /// Where its run last moved the cursor the person sees it by on its tab.
    pub pointer: Option<Pointer>,
    /// How long its run has gone and what it has cost, in figures: so far while it is on, else in all.
    pub count: Option<SharedString>,
}

/// A mission as the view draws it: the snapshot, and the card the harness makes of it.
pub(crate) struct Shown {
    pub key: u64,
    pub snapshot: MissionSnapshot,
    pub card: Card,
    pub preview: Option<Arc<RenderImage>>,
    pub page: Option<Arc<RenderImage>>,
    pub page_css: Option<(f32, f32)>,
    pub pointer: Option<Pointer>,
    pub count: Option<SharedString>,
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
    /// The minute of the clock the content was last drawn again for (`motion.rs`), for what says how long ago.
    drawn_minute: u64,
    started: Instant,
    pub(crate) dark: bool,
    /// The colour of the window's ground, the window's space's.
    ground: gpui::Rgba,
    /// The composer.
    pub(crate) prompt: Entity<AgentPrompt>,
    /// The files that go with its words.
    pub(crate) files: Entity<Tray>,
    /// What came of the last press on a file.
    said: Option<files::Said>,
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
    /// The mission whose trail is open.
    pub(crate) trail: Option<u64>,
    /// The cards of pieces worked on side by side whose whole list is open: the mission, and the line of it.
    pub(crate) open_crews: HashSet<(u64, usize)>,
    pub(crate) note: Option<(SharedString, f64)>,
    pub(crate) chat_scroll: ScrollHandle,
    chat_mark: (Option<u64>, usize),
    /// The frame `breathe` has on its way: its number and when it is due.
    tick: Option<(u64, Instant)>,
    /// Sid's cursor over the page as it is drawn (`view/pointer.rs`), and the frame on its way for it.
    pub(crate) glide: Glide,
    cursor_tick: Option<(u64, Instant)>,
    /// How much the person takes part, as the app's setting has it, and whether its menu is open.
    pub(crate) participation: Participation,
    pub(crate) participation_open: bool,
    ticks: u64,
    on_browser: Option<BrowserOpener>,
    profile: Option<ProfileSource>,
    on_profile_menu: Option<BrowserOpener>,
    on_window_press: Option<WindowPress>,
    /// The link in Sid's words a press began on (`markdown::Links`).
    pub(crate) links: crate::markdown::Links,
}

impl AgentHome {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let prompt = cx
            .new(|cx| AgentPrompt::new(cx, "Ask Sid anything, or give him a mission").multiline());
        let detail = cx.new(|cx| AgentPrompt::new(cx, "Type it here"));
        // The composer's buttons follow what is typed: the arrow, and beside the Stop of a mission at work.
        cx.observe(&prompt, |_, _, cx| cx.notify()).detach();
        let files = cx.new(|_| Tray::default());
        cx.observe(&files, |_, _, cx| cx.notify()).detach();
        let home = Self {
            drawn_minute: 0,
            started: Instant::now(),
            dark: false,
            ground: design_tokens::plain_frame(false),
            prompt,
            files,
            said: None,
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
            trail: None,
            open_crews: HashSet::new(),
            note: None,
            chat_scroll: ScrollHandle::new(),
            chat_mark: (None, 0),
            tick: None,
            glide: Glide::default(),
            cursor_tick: None,
            participation: Participation::default(),
            participation_open: false,
            ticks: 0,
            on_browser: None,
            profile: None,
            on_profile_menu: None,
            on_window_press: None,
            links: Default::default(),
        };
        home.sync_prompt_colors(cx);
        home
    }

    pub fn on_show_browser(&mut self, switch: impl Fn(&mut Window, &mut App) + 'static) {
        self.on_browser = Some(Box::new(switch));
    }

    /// What a press on the top bar's empty places does: the window's, which moves the window as a title bar does.
    pub fn moves_window(
        &mut self,
        press: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static,
    ) {
        self.on_window_press = Some(Box::new(press));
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
                page: mission.page,
                page_css: mission.page_css,
                pointer: mission.pointer,
                count: mission.count,
            })
            .collect();
        self.pictures = pictures;
        self.follow_pointer(cx);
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
        self.words_came_back(words, cx);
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
        SfTheme::new(self.dark, self.ground)
    }

    /// The look of the window: the theme it is in and the colour of its ground. The screen takes it up when it
    /// changes, and not while it stays.
    pub fn set_look(&mut self, dark: bool, ground: gpui::Rgba, cx: &mut Context<Self>) {
        if self.dark == dark && self.ground == ground {
            return;
        }
        self.dark = dark;
        self.ground = ground;
        self.sync_prompt_colors(cx);
        cx.notify();
    }

    pub(crate) fn profile(&self, cx: &App) -> Option<ProfileBadge> {
        self.profile.as_ref().and_then(|profile| profile(cx))
    }

    pub(crate) fn request_profile_menu(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(menu) = &self.on_profile_menu {
            menu(window, cx);
        }
    }

    pub(crate) fn press_window(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(press) = &self.on_window_press {
            press(event, window, cx);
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
                field.set_colors(
                    theme.ink.into(),
                    theme.ink3.into(),
                    theme.t.selection.into(),
                )
            });
        }
    }

    /// The mission whose tab the page shows, for which live frames are wanted.
    pub fn preview_key(&self) -> Option<u64> {
        self.open_key()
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

    /// The question the composer's words are for now, when a card sent the person there.
    pub(crate) fn answering_question(&self) -> Option<&str> {
        let (mission, ask) = self.answering.as_ref()?;
        let shown = self.shown().filter(|shown| shown.key == *mission)?;
        shown
            .snapshot
            .open_ask(ask)
            .map(|ask| ask.question.text.as_str())
    }

    /// Brings what follows from the state up to date before a frame is drawn: which question the detail field is
    /// for, where the conversation is scrolled, whether the note is over.
    pub(crate) fn settle(&mut self, cx: &mut Context<Self>) {
        let now = self.now_ms();
        if self.note.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.note = None;
        }
        if self.said.as_ref().is_some_and(|said| now >= said.until) {
            self.said = None;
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
