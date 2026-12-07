//! Recording what the person does on a page, and doing it again.
//!
//! Recording runs a script of Sid's own in the page's isolated world (`record.js`): the page cannot
//! see it, and nothing typed into a secret field leaves the page. The window asks for the steps
//! seen about seven times a second and keeps them; the page shows a small "Recording" badge with a
//! Stop button.
//!
//! Replay is done in front of the person, step by step, with the control a step is about outlined.
//! A step that is the person's to do (a payment, a sign-in, a secret field, a message that goes
//! out) is outlined and waited for: they press it, or type into it, themselves. A step that cannot
//! be done ends the replay and hands what is left to the agent.

mod person;
mod record;
mod replay;
mod steps;
#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use browser_core::{
    NEW_TAB, NavigationCommand, Routine, RoutineAction, RoutineLine, RoutinePause as Pause,
    RoutineStep, TabId, web_address,
};
use engine_cef::{PageInteraction as Request, PageRequest};
use gpui::{AsyncWindowContext, Context, Task, Timer, WeakEntity, Window};
use serde_json::{Value, json};

use super::{BrowserWindow, page_interaction::PageInteraction};
use crate::{
    app::notifications,
    locale::{phrase, t},
    sidebar::agent::input,
};

pub(crate) use self::replay::routine_prompt;
use self::{person::*, record::*, replay::*, steps::*};

/// How often the recorder asks the page for what it saw.
const POLL: Duration = Duration::from_millis(140);
/// How long a step is given to find its control on the page.
const FIND_FOR: Duration = Duration::from_secs(10);
/// How long a page is given to load.
const LOAD_FOR: Duration = Duration::from_secs(25);


/// A recording that is going on.
pub(super) struct Recording {
    tab: TabId,
    start: String,
    steps: Vec<RoutineStep>,
    last_address: String,
    last_click: Option<Instant>,
    stopping: bool,
    _task: Option<Task<()>>,
}

/// A replay that is going on.
pub(super) struct Replaying {
    routine: String,
    tab: TabId,
    stopping: bool,
    _task: Option<Task<()>>,
}

/// What a replay ended with.
enum End {
    Done,
    /// The person stopped it.
    Stopped,
    /// The step at this place could not be done, and why.
    Failed(usize, String),
}
