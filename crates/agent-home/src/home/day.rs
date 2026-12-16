//! The day the Today rail shows (docs/full-agent-harness.md §3.2, §11.3 W5): the app hands in the lines the harness
//! ordered (`sid_harness::mission::agenda::today`) and asks again while the view is shown; what the person does with
//! a line goes back to the app as a `LiveRequest`.

use std::time::{Duration, Instant};

use gpui::{Context, Window};
use sid_harness::mission::agenda::{Item, Source};

use super::{AgentHome, LiveRequest};

/// How often the app is asked for the day again while the view is shown: runs work, questions come and go, and the
/// times the rail says move on.
const REFRESH: Duration = Duration::from_secs(2);

/// What the person does with a line of the Today rail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TodayAction {
    /// Go to the mission: its card here, or its chat in the browser.
    Open,
    Stop,
    /// Run a scheduled task now.
    RunNow,
    Pause,
    Resume,
    /// Allow the action a scheduled run waits on, once.
    Allow,
    /// Refuse it; the task goes on.
    Skip,
    /// Give the mission's tab back to its run, which waits while the person has it.
    GiveBack,
    /// The person is done with a reminder that came.
    Done,
    /// Put a reminder that came off: for an hour, or until tomorrow morning.
    Snooze {
        tomorrow: bool,
    },
}

/// A page of Settings the rail sends the person to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsPage {
    /// Where scheduled tasks are made and edited.
    Tasks,
    /// Where Google Calendar is connected.
    Apps,
}

/// The day as the app last handed it in.
#[derive(Default)]
pub(crate) struct Day {
    pub(crate) items: Vec<Item>,
    /// Whether a calendar is connected: an empty Upcoming says how to connect one only when none is.
    pub(crate) calendar: bool,
    shown: Option<Instant>,
}

impl AgentHome {
    /// Shows the day: the lines as the harness ordered them, and whether a calendar is connected.
    pub fn show_today(&mut self, items: Vec<Item>, calendar: bool, cx: &mut Context<Self>) {
        self.day.shown = Some(Instant::now());
        if self.day.items != items || self.day.calendar != calendar {
            self.day.items = items;
            self.day.calendar = calendar;
            cx.notify();
        }
    }

    /// Whether the app is to hand in the day again: it never did, or did [`REFRESH`] ago.
    pub fn today_due(&self) -> bool {
        self.day.shown.is_none_or(|at| at.elapsed() >= REFRESH)
    }

    pub(crate) fn act_on_today(
        &mut self,
        source: &Source,
        action: TodayAction,
        cx: &mut Context<Self>,
    ) {
        cx.emit(LiveRequest::Today {
            source: source.clone(),
            action,
        });
    }

    pub(crate) fn open_settings(&mut self, page: SettingsPage, cx: &mut Context<Self>) {
        cx.emit(LiveRequest::Settings(page));
    }

    /// Puts a request in the composer for the person to send as it is, or change first. It begins a mission of its
    /// own.
    pub(crate) fn prepare_for(
        &mut self,
        goal: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prompt
            .update(cx, |prompt, cx| prompt.set_text(goal, cx));
        self.new_mission(window, cx);
    }
}
