use super::*;

impl BrowserWindow {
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
    pub(super) fn routine_state(&self) -> Option<(TabId, bool)> {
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
    pub(super) fn replay_stopping(&self, tab: TabId) -> bool {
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

pub(super) async fn replay(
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

pub(super) enum Flow {
    Next,
    Stop,
}

pub(super) async fn badge_stopped(
    view: &WeakEntity<BrowserWindow>,
    tab: TabId,
    cx: &mut AsyncWindowContext,
) -> bool {
    matches!(
        script(view, tab, Request::REPLAY, json!(["stopped", null]), cx).await,
        Ok(Value::Bool(true))
    )
}

pub(super) async fn pause_ms(milliseconds: u64) {
    Timer::after(Duration::from_millis(milliseconds)).await;
}
