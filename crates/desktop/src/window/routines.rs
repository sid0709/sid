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

use std::time::{Duration, Instant};

use browser_core::{
    NEW_TAB, NavigationCommand, Routine, RoutineAction, RoutineLine, RoutineStep, TabId,
    RoutinePause as Pause, web_address,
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

impl BrowserWindow {
    /// Whether the window is recording.
    pub(crate) fn is_recording(&self) -> bool {
        self.recording.is_some()
    }

    /// Whether the window is replaying a routine.
    pub(crate) fn is_replaying(&self) -> bool {
        self.replaying.is_some()
    }

    /// Whether the tab in front can be recorded: a web page of a profile that is open.
    pub(crate) fn can_record(&self) -> bool {
        self.profile_id.is_some()
            && !self.kind.is_private()
            && self.recording.is_none()
            && self.replaying.is_none()
            && self.tabs.active().is_some_and(|tab| {
                tab.address != NEW_TAB
                    && web_address(&tab.address).is_some()
                    && self.engine.has_page(tab.id)
            })
    }

    /// Starts recording the tab in front.
    pub(crate) fn start_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_popup(window, cx);
        if !self.can_record() {
            return;
        }
        let Some(tab) = self.tabs.active() else {
            return;
        };
        let (id, address) = (tab.id, tab.address.clone());
        let task = cx.spawn_in(window, async move |view, cx| record(view, id, cx).await);
        self.recording = Some(Recording {
            tab: id,
            start: address.clone(),
            steps: Vec::new(),
            last_address: address,
            last_click: None,
            stopping: false,
            _task: Some(task),
        });
        cx.notify();
    }

    /// Asks the recording to end; it ends with the next look at the page.
    pub(crate) fn stop_recording(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_popup(window, cx);
        if let Some(recording) = &mut self.recording {
            recording.stopping = true;
        }
        cx.notify();
    }

    /// What the page saw since the last look. True while the recording goes on.
    fn recorded(&mut self, value: &Value, cx: &mut Context<Self>) -> bool {
        let Some(recording) = &mut self.recording else {
            return false;
        };
        if let Some(address) = self
            .tabs
            .iter()
            .find(|tab| tab.id == recording.tab)
            .map(|tab| tab.address.clone())
        {
            // A page the person went to by the address bar or Back is a step of its own; one a
            // click led to is the click's.
            let clicked = recording
                .last_click
                .is_some_and(|at| at.elapsed() < Duration::from_millis(3_500));
            if address != recording.last_address {
                if !clicked && let Some(url) = web_address(&address).filter(|url| url != NEW_TAB) {
                    recording.steps.push(RoutineStep {
                        action: RoutineAction::Navigate { url },
                        page: String::new(),
                    });
                }
                recording.last_address = address;
            }
        }
        if let Some(steps) = value["steps"].as_array() {
            for step in steps {
                if let Ok(step) = serde_json::from_value::<RoutineStep>(step.clone()) {
                    if matches!(
                        step.action,
                        RoutineAction::Click { .. } | RoutineAction::Key { .. }
                    ) {
                        recording.last_click = Some(Instant::now());
                    }
                    recording.steps.push(step);
                }
            }
        }
        let stop = value["stop"].as_bool().unwrap_or(false) || recording.stopping;
        if stop {
            recording.stopping = true;
        }
        cx.notify();
        !stop
    }

    /// The recording is over: its steps become a routine of the profile.
    fn finish_recording(&mut self, tail: &Value, window: &mut Window, cx: &mut Context<Self>) {
        self.recorded(tail, cx);
        let Some(recording) = self.recording.take() else {
            return;
        };
        let title = tail["title"].as_str().unwrap_or_default();
        let host = web_address(&recording.start)
            .and_then(|address| browser_core::web_host(&address))
            .unwrap_or_default();
        let name = if title.trim().is_empty() {
            phrase("Steps on {}", &[&host])
        } else {
            phrase(
                "Steps on {}",
                &[&title.trim().chars().take(40).collect::<String>()],
            )
        };
        let taken: Vec<String> = self
            .profile
            .preferences
            .agent
            .routines
            .iter()
            .map(|routine| routine.id.clone())
            .collect();
        let routine = Routine::record(
            &name,
            &recording.start,
            recording.steps,
            crate::app::schedules::now(),
            &taken,
        );
        match routine {
            Some(routine)
                if self.profile.preferences.agent.routines.len() < browser_core::MAX_ROUTINES =>
            {
                notifications::show(
                    "Sid",
                    t("Steps recorded"),
                    &phrase("{} was saved in Settings > Agent.", &[&routine.name]),
                    None,
                );
                self.profile.preferences.agent.routines.push(routine);
                self.save_profile();
                self.open_builtin("sid://settings/agent", window, cx);
            }
            Some(_) => notifications::show(
                "Sid",
                t("Steps were not saved"),
                t("Delete a recorded routine in Settings > Agent first."),
                None,
            ),
            None => notifications::show(
                "Sid",
                t("Steps were not saved"),
                t("Nothing was done on the page while recording."),
                None,
            ),
        }
        cx.notify();
    }

    /// Replays a routine of the profile in front of the person.
    pub(crate) fn replay_routine(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.replaying.is_some() || self.recording.is_some() {
            return;
        }
        let Some(routine) = self
            .profile
            .preferences
            .agent
            .routines
            .iter()
            .find(|routine| routine.id == id)
            .cloned()
        else {
            return;
        };
        let tab = if routine.start.is_empty() {
            self.tabs.active().map(|tab| tab.id)
        } else {
            let tab = self.tabs.open(routine.start.clone());
            self.selection_changed(window, cx);
            Some(tab)
        };
        let Some(tab) = tab else { return };
        let task = cx.spawn_in(window, {
            let routine = routine.clone();
            async move |view, cx| replay(view, tab, routine, cx).await
        });
        self.replaying = Some(Replaying {
            routine: routine.id,
            tab,
            stopping: false,
            _task: Some(task),
        });
        cx.notify();
    }

    /// Asks the replay to end at the next step.
    pub(crate) fn stop_replay(&mut self, cx: &mut Context<Self>) {
        if let Some(replaying) = &mut self.replaying {
            replaying.stopping = true;
        }
        cx.notify();
    }

    /// Puts a routine, written as a prompt, in the agent's box for the person to read and send.
    pub(crate) fn routine_as_prompt(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(routine) = self
            .profile
            .preferences
            .agent
            .routines
            .iter()
            .find(|routine| routine.id == id)
        else {
            return;
        };
        let prompt = routine_prompt(routine, 0, None);
        self.sidebar.set_open(true);
        self.sidebar
            .input
            .update(cx, |input, cx| input.set_text(prompt, cx));
        cx.notify();
        let _ = window;
    }

    /// The replay is over.
    fn finished_replay(&mut self, end: End, window: &mut Window, cx: &mut Context<Self>) {
        let Some(replaying) = self.replaying.take() else {
            return;
        };
        let routine = self
            .profile
            .preferences
            .agent
            .routines
            .iter()
            .find(|routine| routine.id == replaying.routine)
            .cloned();
        let name = routine
            .as_ref()
            .map(|routine| routine.name.clone())
            .unwrap_or_default();
        match end {
            End::Done => notifications::show(
                "Sid",
                &phrase("{} finished", &[&name]),
                t("All the steps were done."),
                None,
            ),
            End::Stopped => notifications::show("Sid", &phrase("{} stopped", &[&name]), "", None),
            End::Failed(at, why) => {
                notifications::show("Sid", &phrase("{} could not finish", &[&name]), &why, None);
                // What is left goes to the agent, in the tab the replay was in.
                if let Some(routine) = routine
                    && self.uses_ai()
                    && !self.sidebar.has_run()
                    && self.full_run.is_none()
                    && self
                        .tabs
                        .active()
                        .is_some_and(|tab| tab.id == replaying.tab)
                {
                    let prompt = routine_prompt(&routine, at, Some(&why));
                    self.sidebar.set_open(true);
                    self.sidebar
                        .input
                        .update(cx, |input, cx| input.set_text(prompt, cx));
                    self.submit_agent(window, cx);
                }
            }
        }
        cx.notify();
    }

    /// The tab of the recording or the replay, which stays loaded while it goes on.
    fn routine_state(&self) -> Option<(TabId, bool)> {
        self.recording
            .as_ref()
            .map(|recording| (recording.tab, recording.stopping))
            .or_else(|| {
                self.replaying
                    .as_ref()
                    .map(|replaying| (replaying.tab, replaying.stopping))
            })
    }

    /// Whether the replay was told to stop.
    fn replay_stopping(&self, tab: TabId) -> bool {
        self.replaying
            .as_ref()
            .is_none_or(|replaying| replaying.tab != tab || replaying.stopping)
    }
}

/// A routine's steps from `from` on, as a prompt for the agent. After a failure it says where the
/// replay stopped and why.
pub(crate) fn routine_prompt(routine: &Routine, from: usize, failure: Option<&str>) -> String {
    let mut text = String::new();
    if let Some(why) = failure {
        text.push_str(&phrase(
            "I was repeating the steps I recorded as “{}”, and the step {} could not be done: {}. Carry on from there and finish the steps that are left.",
            &[&routine.name, &(from + 1), &why],
        ));
    } else {
        text.push_str(&phrase(
            "Do these steps on the web in this order, as I did them in “{}”.",
            &[&routine.name],
        ));
    }
    text.push_str("\n\n");
    for (at, step) in routine.steps.iter().enumerate().skip(from) {
        let line = match step.line() {
            RoutineLine::Go(url) => phrase("Open {}", &[&url]),
            RoutineLine::Click(label) => phrase("Click “{}”", &[&label]),
            RoutineLine::Type(label, value) => phrase("Type “{}” into “{}”", &[&value, &label]),
            RoutineLine::TypeSecret(label) => phrase(
                "Ask me to type what goes into “{}” myself, and wait for me",
                &[&label],
            ),
            RoutineLine::Choose(label, value) => phrase("Choose “{}” in “{}”", &[&value, &label]),
            RoutineLine::Scroll => t("Scroll to the part of the page I scrolled to").to_owned(),
            RoutineLine::Wait(ms) => phrase("Wait {} seconds", &[&(ms.div_ceil(1000))]),
            RoutineLine::Key(keys) => phrase("Press {}", &[&keys]),
        };
        text.push_str(&format!("{}. {line}\n", at + 1));
    }
    text.push('\n');
    text.push_str(t(
        "Stop and ask me before paying, signing in, deleting or sending anything.",
    ));
    text
}

/// The recording's loop: asks the page for what it saw until the recording is over.
async fn record(view: WeakEntity<BrowserWindow>, tab: TabId, cx: &mut AsyncWindowContext) {
    let labels = json!({ "recording": t("Recording steps"), "stop": t("Stop") });
    loop {
        Timer::after(POLL).await;
        let state = view.update_in(cx, |browser, _, _| browser.routine_state());
        let Ok(Some((current, stopping))) = state else {
            return;
        };
        if current != tab {
            return;
        }
        let command = if stopping { "stop" } else { "tick" };
        // A page that is loading, or that the person has left, has nothing to ask yet.
        let Ok(value) = script(&view, tab, Request::RECORD, json!([command, labels]), cx).await
        else {
            if stopping {
                let _ = view.update_in(cx, |browser, window, cx| {
                    browser.finish_recording(&Value::Null, window, cx)
                });
                return;
            }
            continue;
        };
        let more = view
            .update_in(cx, |browser, window, cx| {
                if browser.recorded(&value, cx) {
                    true
                } else {
                    browser.finish_recording(&value, window, cx);
                    false
                }
            })
            .unwrap_or(false);
        if !more {
            return;
        }
    }
}

/// Runs a script of Sid's in the world of the tab's page and answers what it returned.
async fn script(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    source: &'static str,
    input: Value,
    cx: &mut AsyncWindowContext,
) -> Result<Value, String> {
    let address = view
        .update_in(cx, |browser, _, _| {
            browser
                .tabs
                .iter()
                .find(|item| item.id == tab)
                .map(|item| item.address.clone())
        })
        .map_err(|error| error.to_string())?
        .ok_or("The tab is closed.")?;
    let page = PageInteraction {
        view: view.clone(),
        tab,
        address,
    };
    let world = page.world(cx).await?;
    let reply = page
        .request(
            PageRequest::Interact(Request::Script {
                world,
                source,
                input,
            }),
            Duration::from_secs(8),
            cx,
        )
        .await?;
    Ok(reply["result"]["value"].clone())
}

/// A request to the page that is not a script: the pointer, the keyboard, typed text.
async fn input_request(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    request: PageRequest,
    cx: &mut AsyncWindowContext,
) -> Result<Value, String> {
    let address = view
        .update_in(cx, |browser, _, _| {
            browser
                .tabs
                .iter()
                .find(|item| item.id == tab)
                .map(|item| item.address.clone())
        })
        .map_err(|error| error.to_string())?
        .ok_or("The tab is closed.")?;
    PageInteraction {
        view: view.clone(),
        tab,
        address,
    }
    .request(request, Duration::from_secs(8), cx)
    .await
}

async fn replay(
    view: WeakEntity<BrowserWindow>,
    tab: TabId,
    routine: Routine,
    cx: &mut AsyncWindowContext,
) {
    let end = run_steps(&view, tab, &routine, cx).await;
    // The outline and the badge come off the page, wherever it is now.
    let _ = script(&view, tab, Request::REPLAY, json!(["end", null]), cx).await;
    let _ = view.update_in(cx, |browser, window, cx| {
        browser.finished_replay(end, window, cx)
    });
}

async fn run_steps(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    routine: &Routine,
    cx: &mut AsyncWindowContext,
) -> End {
    let total = routine.steps.len();
    // The page of the first step is the routine's start, which the tab was opened at: it is given
    // time to load before anything is looked for.
    if wait_for_load(view, tab, cx).await.is_err() {
        return End::Failed(0, t("The page did not load.").to_owned());
    }
    for (at, step) in routine.steps.iter().enumerate() {
        let stopping = view
            .update_in(cx, |browser, _, _| browser.replay_stopping(tab))
            .unwrap_or(true);
        if stopping || badge_stopped(view, tab, cx).await {
            return End::Stopped;
        }
        let label = phrase("Replaying: step {} of {}", &[&(at + 1), &total]);
        let _ = script(
            view,
            tab,
            Request::REPLAY,
            json!(["badge", { "text": label, "stop": t("Stop") }]),
            cx,
        )
        .await;
        match do_step(view, tab, step, cx).await {
            Ok(Flow::Next) => {}
            Ok(Flow::Stop) => return End::Stopped,
            Err(why) => return End::Failed(at, why),
        }
    }
    End::Done
}

enum Flow {
    Next,
    Stop,
}

async fn badge_stopped(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    cx: &mut AsyncWindowContext,
) -> bool {
    matches!(
        script(view, tab, Request::REPLAY, json!(["stopped", null]), cx).await,
        Ok(Value::Bool(true))
    )
}

async fn pause_ms(milliseconds: u64) {
    Timer::after(Duration::from_millis(milliseconds)).await;
}

/// Waits until the tab has stopped loading.
async fn wait_for_load(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    let started = Instant::now();
    pause_ms(350).await;
    loop {
        let loading = view
            .update_in(cx, |browser, _, _| {
                browser
                    .tabs
                    .iter()
                    .find(|item| item.id == tab)
                    .map(|item| item.navigation.loading)
            })
            .map_err(|error| error.to_string())?
            .ok_or("The tab is closed.")?;
        if !loading {
            pause_ms(250).await;
            return Ok(());
        }
        if started.elapsed() > LOAD_FOR {
            return Err(t("The page did not load.").into());
        }
        pause_ms(200).await;
    }
}

/// Finds the control a step is about, waiting for the page to show it. The answer is where it is.
async fn find(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    target: &browser_core::RoutineTarget,
    cx: &mut AsyncWindowContext,
) -> Result<Value, String> {
    let started = Instant::now();
    loop {
        let found = script(
            view,
            tab,
            Request::REPLAY,
            json!(["find", { "target": target }]),
            cx,
        )
        .await;
        if let Ok(found) = &found
            && found["found"].as_bool() == Some(true)
        {
            return Ok(found.clone());
        }
        if started.elapsed() > FIND_FOR {
            return Err(phrase(
                "“{}” was not found on the page.",
                &[&target.label()],
            ));
        }
        pause_ms(300).await;
    }
}

async fn do_step(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    step: &RoutineStep,
    cx: &mut AsyncWindowContext,
) -> Result<Flow, String> {
    match &step.action {
        RoutineAction::Navigate { url } => {
            let same = view
                .update_in(cx, |browser, _, _| {
                    browser
                        .tabs
                        .iter()
                        .find(|item| item.id == tab)
                        .is_some_and(|item| item.address == *url)
                })
                .unwrap_or(false);
            if !same {
                let url = url.clone();
                let sent = view
                    .update_in(cx, |browser, _, _| {
                        browser.engine.command(tab, NavigationCommand::Load(url))
                    })
                    .map_err(|error| error.to_string())?;
                if !sent {
                    return Err(t("The page could not be opened.").into());
                }
                wait_for_load(view, tab, cx).await?;
            }
            Ok(Flow::Next)
        }
        RoutineAction::Click { target } => {
            let spot = find(view, tab, target, cx).await?;
            let (x, y) = (
                spot["x"].as_f64().unwrap_or(0.),
                spot["y"].as_f64().unwrap_or(0.),
            );
            if let Some(pause) = step.pause() {
                let note = match pause {
                    Pause::Serious(kind) => {
                        phrase("{}: press it yourself to go on", &[&t(kind.words())])
                    }
                    Pause::Secret => t("Type it yourself to go on").to_owned(),
                };
                return wait_for_the_person(view, tab, "wait_click", &note, cx).await;
            }
            mark(view, tab, "", cx).await;
            pause_ms(450).await;
            pointer(view, tab, x, y, cx).await?;
            let _ = script(view, tab, Request::REPLAY, json!(["clear", null]), cx).await;
            pause_ms(450).await;
            Ok(Flow::Next)
        }
        RoutineAction::Type { target, text, .. } => {
            find(view, tab, target, cx).await?;
            if step.pause().is_some() {
                let note = t("Type it yourself, then press Enter or Tab").to_owned();
                return wait_for_the_person(view, tab, "wait_value", &note, cx).await;
            }
            mark(view, tab, "", cx).await;
            pause_ms(350).await;
            let prepared = script(
                view,
                tab,
                Request::REPLAY,
                json!(["prepare_type", null]),
                cx,
            )
            .await?;
            if prepared.as_bool() != Some(true) {
                return Err(phrase("“{}” could not be typed into.", &[&target.label()]));
            }
            input_request(view, tab, PageRequest::Type(text.clone()), cx).await?;
            let _ = script(view, tab, Request::REPLAY, json!(["clear", null]), cx).await;
            pause_ms(250).await;
            Ok(Flow::Next)
        }
        RoutineAction::Select { target, value } => {
            find(view, tab, target, cx).await?;
            mark(view, tab, "", cx).await;
            pause_ms(350).await;
            let chosen = script(
                view,
                tab,
                Request::REPLAY,
                json!(["select", { "value": value }]),
                cx,
            )
            .await?;
            let _ = script(view, tab, Request::REPLAY, json!(["clear", null]), cx).await;
            if chosen.as_bool() != Some(true) {
                return Err(phrase(
                    "“{}” is not one of the choices of “{}”.",
                    &[&value, &target.label()],
                ));
            }
            pause_ms(250).await;
            Ok(Flow::Next)
        }
        RoutineAction::Scroll { y } => {
            script(
                view,
                tab,
                Request::REPLAY,
                json!(["scroll", { "y": y }]),
                cx,
            )
            .await?;
            pause_ms(300).await;
            Ok(Flow::Next)
        }
        RoutineAction::Wait { ms } => {
            pause_ms((*ms).min(10_000)).await;
            Ok(Flow::Next)
        }
        RoutineAction::Key { keys } => {
            if step.pause().is_some() {
                let note = t("Press Enter yourself to go on").to_owned();
                // The field has the keyboard: the person presses the key.
                return wait_for_key(view, tab, &note, cx).await;
            }
            for chord in keys.split_whitespace() {
                let mut params = input::key(chord)?;
                input_request(view, tab, PageRequest::Key(params.clone()), cx).await?;
                params["type"] = json!("keyUp");
                params["text"] = json!("");
                if let Some(map) = params.as_object_mut() {
                    map.remove("commands");
                }
                input_request(view, tab, PageRequest::Key(params), cx).await?;
            }
            pause_ms(400).await;
            Ok(Flow::Next)
        }
    }
}

/// Outlines the control the step is about, with a note when there is one.
async fn mark(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    note: &str,
    cx: &mut AsyncWindowContext,
) {
    let _ = script(
        view,
        tab,
        Request::REPLAY,
        json!(["mark", { "text": note }]),
        cx,
    )
    .await;
}

/// The mouse goes to the point, presses and lets go, as a person's does.
async fn pointer(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    x: f64,
    y: f64,
    cx: &mut AsyncWindowContext,
) -> Result<(), String> {
    for (kind, button, held, count) in [
        ("mouseMoved", "none", 0, 0),
        ("mousePressed", "left", 1, 1),
        ("mouseReleased", "left", 0, 1),
    ] {
        input_request(
            view,
            tab,
            PageRequest::Mouse(json!({
                "type": kind, "x": x, "y": y, "button": button,
                "buttons": held, "clickCount": count, "modifiers": 0
            })),
            cx,
        )
        .await?;
    }
    Ok(())
}

/// The step is the person's: the control is outlined with a note, and the replay waits until they
/// press it (`wait_click`) or type in it (`wait_value`).
async fn wait_for_the_person(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    command: &'static str,
    note: &str,
    cx: &mut AsyncWindowContext,
) -> Result<Flow, String> {
    mark(view, tab, note, cx).await;
    loop {
        let stopping = view
            .update_in(cx, |browser, _, _| browser.replay_stopping(tab))
            .unwrap_or(true);
        if stopping || badge_stopped(view, tab, cx).await {
            return Ok(Flow::Stop);
        }
        // A slice of the wait at a time: a request that lasts is dropped by the page connection.
        match script(
            view,
            tab,
            Request::REPLAY,
            json!([command, { "ms": 3_000 }]),
            cx,
        )
        .await
        {
            Ok(Value::Bool(true)) => {
                let _ = script(view, tab, Request::REPLAY, json!(["clear", null]), cx).await;
                pause_ms(500).await;
                return Ok(Flow::Next);
            }
            Ok(_) => {}
            // The page moved on while the person was acting: that is the step done.
            Err(_) => {
                pause_ms(500).await;
                return Ok(Flow::Next);
            }
        }
    }
}

/// A step of keys at a serious place: waits for the person to press them, which the page shows as
/// moving on (its address or its controls change). The note stays on the control that has focus.
async fn wait_for_key(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    note: &str,
    cx: &mut AsyncWindowContext,
) -> Result<Flow, String> {
    mark(view, tab, note, cx).await;
    let started = Instant::now();
    let before = view
        .update_in(cx, |browser, _, _| {
            browser
                .tabs
                .iter()
                .find(|item| item.id == tab)
                .map(|item| item.address.clone())
        })
        .ok()
        .flatten();
    loop {
        let stopping = view
            .update_in(cx, |browser, _, _| browser.replay_stopping(tab))
            .unwrap_or(true);
        if stopping || badge_stopped(view, tab, cx).await {
            return Ok(Flow::Stop);
        }
        let now = view
            .update_in(cx, |browser, _, _| {
                browser
                    .tabs
                    .iter()
                    .find(|item| item.id == tab)
                    .map(|item| item.address.clone())
            })
            .ok()
            .flatten();
        if now != before {
            pause_ms(500).await;
            return Ok(Flow::Next);
        }
        if started.elapsed() > Duration::from_secs(600) {
            return Err(t("Nobody pressed it in time.").into());
        }
        pause_ms(400).await;
    }
}

#[cfg(test)]
mod tests {
    use browser_core::{Moment, Routine, RoutineTarget};

    use super::*;

    fn routine() -> Routine {
        let field = |name: &str, input: &str| RoutineTarget {
            role: "textbox".into(),
            name: name.into(),
            input: input.into(),
            ..RoutineTarget::default()
        };
        Routine::record(
            "Order tea",
            "https://tea.example/",
            vec![
                RoutineStep {
                    action: RoutineAction::Navigate {
                        url: "https://tea.example/".into(),
                    },
                    page: String::new(),
                },
                RoutineStep {
                    action: RoutineAction::Type {
                        target: field("Search", "search"),
                        text: "green tea".into(),
                        secret: false,
                    },
                    page: "https://tea.example/".into(),
                },
                RoutineStep {
                    action: RoutineAction::Type {
                        target: field("Password", "password"),
                        text: "hunter2".into(),
                        secret: false,
                    },
                    page: "https://tea.example/login".into(),
                },
                RoutineStep {
                    action: RoutineAction::Click {
                        target: RoutineTarget {
                            role: "button".into(),
                            name: "Pay now".into(),
                            tag: "button".into(),
                            ..RoutineTarget::default()
                        },
                    },
                    page: "https://tea.example/checkout".into(),
                },
            ],
            Moment::new(2026, 12, 6, 12, 0).unwrap(),
            &[],
        )
        .unwrap()
    }

    #[test]
    fn a_routine_becomes_a_numbered_prompt_that_keeps_no_secret() {
        let (prompt, missing) =
            crate::locale::testing::drawn_in(false, || routine_prompt(&routine(), 0, None));
        assert!(missing.is_empty());
        assert!(prompt.starts_with("Do these steps on the web"), "{prompt}");
        assert!(prompt.contains("1. Open https://tea.example/"), "{prompt}");
        assert!(
            prompt.contains("2. Type “green tea” into “Search”"),
            "{prompt}"
        );
        assert!(
            prompt.contains("3. Ask me to type what goes into “Password” myself"),
            "{prompt}"
        );
        assert!(prompt.contains("4. Click “Pay now”"), "{prompt}");
        assert!(prompt.contains("Stop and ask me before paying"), "{prompt}");
        assert!(!prompt.contains("hunter2"));
    }

    #[test]
    fn after_a_failure_the_prompt_says_where_it_stopped_and_lists_what_is_left() {
        let (prompt, _) = crate::locale::testing::drawn_in(false, || {
            routine_prompt(&routine(), 2, Some("“Password” was not found on the page."))
        });
        assert!(prompt.contains("the step 3 could not be done"), "{prompt}");
        assert!(!prompt.contains("1. Open"), "{prompt}");
        assert!(prompt.contains("3. Ask me to type"), "{prompt}");
        assert!(prompt.contains("4. Click “Pay now”"), "{prompt}");
    }

    #[test]
    fn the_prompt_is_in_korean_for_every_part_of_it() {
        let (prompt, missing) = crate::locale::testing::drawn_in(true, || {
            routine_prompt(&routine(), 1, Some("failed"))
        });
        assert!(missing.is_empty(), "no Korean for: {missing:?}");
        assert!(!prompt.contains("Do these steps"), "{prompt}");
        assert!(prompt.contains("Pay now"), "{prompt}");
    }
}
