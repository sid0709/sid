//! A window that hosts a scheduled task's run. The run has a tab of its own, opened behind the
//! tab the person is on and parked out of sight; its page is a map and the run reads, scrolls and
//! follows links by itself. What could change a page waits for the person in Settings, where they
//! can Allow it once, Skip it or Stop the task; a notification says when one waits.
//!
//! Scheduled runs share the window's slots with other runs. A run stops when it leaves the task's
//! sites or when it needs the person for anything the approvals do not cover.

mod host;
mod poll;
mod stop;

use std::{
    collections::HashSet,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender},
    },
};

use browser_core::{
    Approval, Moment, NEW_TAB, RunRecord, RunStatus, Schedule, TabId, address_allowed, web_address,
};
use engine_cef::Viewport;
use gpui::{App, Context, Window};
use raw_window_handle::HasWindowHandle;

use super::{
    BrowserWindow,
    runs::{approval_is_current, next_background_event},
};
use crate::{
    agent_settings::AgentHub,
    locale::t,
    sidebar::agent::{Event, Request, Run, RunCommand, Started, Told},
};

use self::stop::note;

/// Why a window could not start a scheduled run.
pub(crate) enum StartError {
    /// It cannot take one now: the app tries another window, or this one a moment later.
    Busy,
    /// The run cannot start at all (no model key, say): the occurrence is kept as a failure.
    Failed(String),
}

/// How a waiting action is answered.
enum Slot {
    /// An action of the browser thread, which waits on this line.
    Browser(Sender<bool>),
    /// A question of the harness about something that cannot be taken back (`RunCommand::Answer`).
    Question(String),
}

struct Waiting {
    id: String,
    address: String,
    slot: Slot,
}

/// A scheduled run this window hosts.
pub(super) struct Hosted {
    schedule: String,
    title: String,
    sites: Vec<String>,
    /// Names the run in the state file: the task and the occurrence.
    record: String,
    folder: String,
    pub(super) tab: TabId,
    pub(super) run: Run,
    asks: Receiver<Request>,
    waiting: Vec<Waiting>,
    /// Questions of the harness already seen, so that each is kept once.
    questions: HashSet<String>,
    steps: Vec<String>,
    counter: u32,
    /// Set when the page could not be parked: the run ends with it.
    failure: Option<String>,
    paused: Arc<AtomicBool>,
    deferred: Option<Event>,
}

pub(super) struct ScheduledRunView<'a> {
    pub(super) tab: TabId,
    pub(super) title: &'a str,
    pub(super) step: &'a str,
    pub(super) waiting: bool,
    pub(super) paused: bool,
    pub(super) elapsed: u64,
}

/// What the person is told when a run ends for what the approvals do not cover.
const NEEDS_YOU: &str = "The task needs you";
