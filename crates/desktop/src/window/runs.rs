//! Browser runs started from the Runs panel. Each owns one tab and uses the same
//! browser-action approval gate as a scheduled task.

mod background;
mod manager;
mod panel;
mod parallel;
mod result;
#[cfg(test)]
mod tests;

use std::{
    collections::{HashSet, VecDeque},
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, TryRecvError},
    },
    time::Instant,
};

use browser_core::{NEW_TAB, NavigationCommand, TabId, address_allowed};
use engine_cef::{Engine, Viewport};
use gpui::{AppContext as _, Context, Entity, Window};
use raw_window_handle::HasWindowHandle;

use super::BrowserWindow;
use crate::{
    address_bar::AddressBar,
    agent_settings::AgentHub,
    locale::t,
    sidebar::agent::{Command, Event, Request, Run, Started},
};

pub(crate) use self::result::{Ending, SavedResult};
pub(super) use self::manager::{approval_is_current, next_background_event};
use self::{background::*, manager::*, result::*};

const MAX_ACTIVE: usize = 3;
const MAX_FINISHED: usize = 30;
const MAX_PROMPT_CHARS: usize = 4_000;
const RESULT_LIMIT: usize = 64 * 1024;
const RESULT_FILE: &str = "background-result.json";

pub(in crate::window) struct RunManager {
    pub(in crate::window) scheduled: Vec<super::scheduled::Hosted>,
    input: Entity<AddressBar>,
    active: Vec<BackgroundRun>,
    finished: VecDeque<FinishedRun>,
    error: Option<String>,
    last_elapsed_refresh: Instant,
}

struct BackgroundRun {
    title: String,
    sites: Vec<String>,
    run: Run,
    asks: Receiver<Request>,
    trace: String,
    directory: PathBuf,
    paused: Arc<AtomicBool>,
    deferred: Option<Event>,
    approval: Option<Approval>,
    next_approval: u64,
    questions: HashSet<String>,
    step: String,
    failure: Option<String>,
}

enum Decision {
    Browser(Sender<bool>),
    Question(String),
}

struct Approval {
    id: u64,
    text: String,
    address: String,
    decision: Decision,
}
