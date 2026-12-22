//! The Full Agent is a second view of the panel's chats, not a second agent (docs/full-agent-harness.md). A
//! mission begun there is the chat of a tab of its own, begun as the panel begins a task (`submit.rs`), and the
//! panel's pump hears its run (`events.rs`). The view is handed each of its missions as the harness keeps it: its
//! snapshot, its tab as its run last saw it, how long the run has gone and what it has cost, and the pictures it made
//! (`sync_full_missions`). What the person does there comes back as the harness's intent for one mission and goes
//! through the one rule of both views (`mission.rs`). The window's own part is the tabs: where a mission begins, and
//! which tab the person is shown.

mod live;

use std::collections::HashMap;

use agent_home::{LiveMission, LiveRequest, Participation, Pointer};
use browser_core::{AgentSettings, NEW_TAB};
use gpui::{Context, Window};
use sid_harness::mission::{Intent, Line};

use super::{agent::Preview, timer::Count};
use crate::{agent_settings::AgentHub, locale::t, window::BrowserWindow};

/// How much the person takes part, as the app's agent settings have it: the panel's pill and the Full Agent's show the
/// same.
pub(crate) fn full_participation(cx: &gpui::App) -> Participation {
    let settings = cx.global::<AgentHub>().settings();
    if settings.read_only {
        Participation::ReadOnly
    } else if settings.decides {
        Participation::Auto
    } else if settings.steps {
        Participation::Steps
    } else {
        Participation::AskFirst
    }
}

/// The chats of the window that the Full Agent shows as its missions.
#[derive(Default)]
pub(crate) struct FullMissions {
    /// Their numbers, the newest first.
    serials: Vec<u64>,
    /// Each mission's tab as its run last saw it, and which look that was, counted.
    previews: HashMap<u64, (Preview, u64)>,
    /// Previews that left the list, for the window to take out of the GPU's atlas at its next turn.
    gone: Vec<Preview>,
    looks: u64,
    /// Where each mission's run last moved its cursor on its tab, and the moves, counted.
    cursors: HashMap<u64, Pointer>,
    moves: u64,
    live: live::Capture,
    /// What the view was last handed: each mission's number, how far its snapshot was and when it last changed,
    /// the look its preview was, the move of its cursor, and what its run had come to.
    shown: Vec<Shown>,
}

type Shown = (u64, u64, u64, u64, u64, Option<Count>);

impl FullMissions {
    pub(super) fn has(&self, serial: u64) -> bool {
        self.serials.contains(&serial)
    }
}

impl BrowserWindow {
    /// Whether the chat on screen, or the one swapped in for a moment, is a mission of the Full Agent.
    pub(super) fn shows_in_full_agent(&self) -> bool {
        self.full.has(self.sidebar.serial())
    }

    /// The tab of the chat on screen as its run's last look saw it, kept for its mission's card and page. The one it
    /// replaces leaves the GPU's atlas: the view is handed the new one before it draws again.
    pub(super) fn keep_full_preview(&mut self, preview: Preview, window: &mut Window) {
        self.full.looks += 1;
        if let Some((old, _)) = self
            .full
            .previews
            .insert(self.sidebar.serial(), (preview, self.full.looks))
        {
            for image in old.images() {
                let _ = window.drop_image(image);
            }
        }
    }

    /// Where the run of the chat on screen moved its cursor on its tab, for its mission's page; none when it put the
    /// cursor away.
    pub(super) fn keep_full_cursor(&mut self, point: Option<(f64, f64, bool)>) {
        let serial = self.sidebar.serial();
        match point {
            Some((x, y, click)) => {
                self.full.moves += 1;
                let pointer = Pointer {
                    x: x as f32,
                    y: y as f32,
                    click,
                    moved: self.full.moves,
                };
                self.full.cursors.insert(serial, pointer);
            }
            None => {
                self.full.cursors.remove(&serial);
            }
        }
    }

    /// Takes the previews that left the list out of the GPU's atlas: the view was handed its missions without them.
    pub(super) fn drop_gone_previews(&mut self, window: &mut Window) {
        for preview in self.full.gone.drain(..) {
            for image in preview.images() {
                let _ = window.drop_image(image);
            }
        }
    }

    /// Hands the Full Agent its missions as they are now, when anything of them changed since it was last handed
    /// them. A mission whose chat went (its tab closed, or the chat began anew) leaves the list; a preview goes
    /// when its run ended.
    pub(crate) fn sync_full_missions(&mut self, cx: &mut Context<Self>) {
        let Some(home) = self.agent.clone() else {
            return;
        };
        let sidebar = &self.sidebar;
        let is_mission = |serial: &u64| {
            sidebar
                .snapshot_of(*serial)
                .is_some_and(|mission| !mission.lines.is_empty())
        };
        self.full.serials.retain(is_mission);
        let gone = &mut self.full.gone;
        self.full.previews.retain(|serial, (preview, _)| {
            let running = sidebar.chat_running(*serial);
            if !running {
                gone.push(preview.clone());
            }
            running
        });
        self.full
            .cursors
            .retain(|serial, _| sidebar.chat_running(*serial));
        let (previews, cursors) = (&self.full.previews, &self.full.cursors);
        // A count goes on every second: the view is handed it while the person sees the view.
        let seen = self.full_agent;
        let count = |serial: &u64| sidebar.count_of(*serial).filter(|_| seen);
        let stand = |serial: &u64| -> Option<Shown> {
            let mission = sidebar.snapshot_of(*serial)?;
            let look = previews.get(serial).map_or(0, |(_, look)| *look);
            let moved = cursors.get(serial).map_or(0, |pointer| pointer.moved);
            let (seq, updated) = (mission.seq, mission.updated_ms);
            Some((*serial, seq, updated, look, moved, count(serial)))
        };
        if self
            .full
            .serials
            .iter()
            .map(stand)
            .eq(self.full.shown.iter().copied().map(Some))
        {
            return;
        }
        let shown: Vec<Shown> = self.full.serials.iter().filter_map(stand).collect();
        let missions: Vec<LiveMission> = self
            .full
            .serials
            .iter()
            .filter_map(|serial| {
                Some(LiveMission {
                    key: *serial,
                    snapshot: sidebar.snapshot_of(*serial)?.clone(),
                    preview: previews
                        .get(serial)
                        .map(|(preview, _)| preview.card.clone()),
                    page: previews
                        .get(serial)
                        .map(|(preview, _)| preview.page.clone()),
                    page_css: previews.get(serial).map(|(preview, _)| preview.css),
                    pointer: cursors.get(serial).copied(),
                    count: count(serial).map(|count| count.words().into()),
                })
            })
            .collect();
        let pictures = missions
            .iter()
            .flat_map(|mission| &mission.snapshot.lines)
            .filter_map(|line| match line {
                Line::Picture { path } => {
                    let image = sidebar.pictures.get(path)?;
                    Some((path.clone(), image.clone()))
                }
                _ => None,
            })
            .collect();
        self.full.shown = shown;
        home.update(cx, |home, cx| home.show_missions(missions, pictures, cx));
    }

    /// Does what the person asked in the Full Agent view, as the panel does it.
    pub(crate) fn full_agent_request(
        &mut self,
        request: &LiveRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match request {
            LiveRequest::Start { goal } => self.start_full_mission(goal.clone(), window, cx),
            LiveRequest::Tell { mission, intent } => {
                self.tell_full_mission(*mission, intent.clone(), window, cx);
            }
            LiveRequest::OpenTab { mission } => self.open_full_mission_tab(*mission, window, cx),
            LiveRequest::OpenPiece {
                mission,
                piece,
                page,
            } => {
                let tab = piece.and_then(|piece| {
                    self.with_chat(*mission, |browser| browser.sidebar.tab_of(piece))
                        .flatten()
                });
                self.show_browser(window, cx);
                self.show_piece(tab, page.clone(), window, cx);
            }
            LiveRequest::Dismiss { mission } => {
                self.full.serials.retain(|serial| serial != mission);
            }
            LiveRequest::OpenLink { address } => {
                self.show_browser(window, cx);
                self.open_url(address.clone(), true, window, cx);
            }
            LiveRequest::Today { source, action } => {
                self.today_request(source, *action, window, cx);
            }
            LiveRequest::Settings(page) => self.open_settings_page(*page, window, cx),
            // The panel's setting, the same as its pill chooses (`composer/menus.rs`).
            LiveRequest::Participation(choice) => {
                let choice = *choice;
                cx.global::<AgentHub>()
                    .change(move |settings: &mut AgentSettings| {
                        settings.read_only = choice == Participation::ReadOnly;
                        settings.decides = choice == Participation::Auto;
                        settings.steps = choice == Participation::Steps;
                    });
            }
        }
        // The view shows what came of it at once.
        self.sync_full_missions(cx);
    }

    /// Begins a mission as the panel begins a task, in a blank tab whose chat is new: nothing the person has open,
    /// and nothing said in another chat, is given to it unasked. It runs beside the missions there are.
    fn start_full_mission(&mut self, goal: String, window: &mut Window, cx: &mut Context<Self>) {
        if let Err(error) = cx.global::<AgentHub>().provider() {
            self.full_agent_could_not_begin(goal, error, cx);
            return;
        }
        self.follow_active_chat(cx);
        let blank = self
            .tabs
            .active()
            .filter(|tab| tab.address == NEW_TAB && !self.background_run_owns(tab.id))
            .map(|tab| tab.id)
            .filter(|_| self.sidebar.is_blank());
        let tab = blank.unwrap_or_else(|| self.tabs.open(NEW_TAB.into()));
        self.follow_active_chat(cx);
        self.selection_changed(window, cx);
        if self.begin_run(tab, goal.clone(), false, cx) && self.sidebar.run.is_some() {
            let serial = self.sidebar.serial();
            self.full.serials.retain(|known| *known != serial);
            self.full.serials.insert(0, serial);
            return;
        }
        // Why it could not begin is the last line of the tab's chat.
        let why = self
            .sidebar
            .last_line()
            .unwrap_or_else(|| t("Stopped.").into());
        if blank.is_none() {
            self.change_tabs(|tabs| tabs.close(tab));
        }
        self.full_agent_could_not_begin(goal, why, cx);
    }

    /// What the person did in a mission of the Full Agent, through the one rule of both views (`mission.rs`). The
    /// mission's chat may wait out of sight, its run going on: it comes in for this. What was not done is said in
    /// the view, and the person who takes the tab over is shown it, in the browser.
    fn tell_full_mission(
        &mut self,
        serial: u64,
        intent: Intent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let typed = match &intent {
            Intent::Type { text } => Some(text.clone()),
            _ => None,
        };
        if !self.sidebar.chat_running(serial) {
            // Words that begin the mission's next run need a model to call, as a new mission does.
            if let Some(words) = &typed
                && let Err(error) = cx.global::<AgentHub>().provider()
            {
                self.full_agent_could_not_begin(words.clone(), error, cx);
                return;
            }
            self.front_full_mission_tab(serial, window, cx);
        }
        let acted = self.with_chat(serial, |browser| {
            let acted = browser.act_on_mission_with(intent, false, cx);
            // Why a run could not begin is the last line of the mission's chat.
            let why = (acted.began == Some(false))
                .then(|| browser.sidebar.last_line())
                .flatten();
            (acted, why)
        });
        let Some((acted, why)) = acted else {
            self.say_in_full_agent(t("That mission is no longer open.").into(), cx);
            return;
        };
        if acted.began == Some(false) {
            let why = why.unwrap_or_else(|| t("Stopped.").into());
            match typed {
                Some(words) => self.full_agent_could_not_begin(words, why, cx),
                None => self.say_in_full_agent(why, cx),
            }
        } else if let Some(words) = acted.refusal() {
            self.say_in_full_agent(words, cx);
        } else if acted.effects.begin.is_some()
            && !self.sidebar.chat_running(serial)
            && let Err(error) = cx.global::<AgentHub>().provider()
        {
            // The task waits in the mission's chat for a model to call.
            self.say_in_full_agent(error, cx);
        }
        if acted.effects.taken == Some(true) {
            // The person is shown the tab they took, with its chat beside it: that is where they give it back.
            self.open_full_mission_tab(serial, window, cx);
            self.sidebar.set_open(true);
            window.refresh();
        }
    }

    /// Brings the tab of a mission with no run going on to the front, in the browser behind the view: what the
    /// person does next may begin its next run, and a run begins in the tab in front, as a new mission's does.
    fn front_full_mission_tab(&mut self, serial: u64, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self
            .with_chat(serial, |browser| browser.sidebar.shown_tab())
            .flatten();
        let front = self.tabs.active().map(|tab| tab.id);
        if let Some(tab) = tab.filter(|tab| Some(*tab) != front)
            && self.tabs.activate(tab)
        {
            self.dismiss_popup();
            self.selection_changed(window, cx);
        }
    }

    /// Shows a mission's tab in the browser: the one its run works in, else the last it went to.
    fn open_full_mission_tab(&mut self, serial: u64, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self
            .with_chat(serial, |browser| browser.sidebar.shown_tab())
            .flatten();
        self.show_browser(window, cx);
        if let Some(tab) = tab {
            self.activate(tab, window, cx);
        }
        self.focus_page(window);
    }

    /// A mission, or its next run, could not begin: the view says why, and the person has their words back.
    fn full_agent_could_not_begin(&mut self, words: String, why: String, cx: &mut Context<Self>) {
        if let Some(home) = &self.agent {
            home.update(cx, |home, cx| home.could_not_begin(words, why, cx));
        }
    }

    fn say_in_full_agent(&mut self, words: String, cx: &mut Context<Self>) {
        if let Some(home) = &self.agent {
            home.update(cx, |home, cx| home.say(words, cx));
        }
    }

    /// Brings the Full Agent's mission of this chat forward in its view. Whether it is one.
    pub(super) fn show_in_full_agent(&mut self, serial: u64, cx: &mut Context<Self>) -> bool {
        if !self.full.has(serial) {
            return false;
        }
        if let Some(home) = &self.agent {
            home.update(cx, |home, cx| home.show_mission(serial, cx));
        }
        true
    }

    pub(super) fn focus_full_prompt(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.full_agent
            && let Some(home) = &self.agent
        {
            home.update(cx, |home, cx| home.focus_live_prompt(window, cx));
        }
    }
}
