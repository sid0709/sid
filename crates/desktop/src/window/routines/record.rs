use super::*;

impl BrowserWindow {
    /// Whether the window is recording.
    pub(crate) fn is_recording(&self) -> bool {
        self.recording.is_some()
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
    pub(super) fn recorded(&mut self, value: &Value, cx: &mut Context<Self>) -> bool {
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
}

/// The recording's loop: asks the page for what it saw until the recording is over.
pub(super) async fn record(
    view: WeakEntity<BrowserWindow>,
    tab: TabId,
    cx: &mut AsyncWindowContext,
) {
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
pub(super) async fn script(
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
pub(super) async fn input_request(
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
