//! The `Browser` port of the agent: what it sees of the tab and the actions it takes in it.

use super::*;

impl Browser for TabBrowser {
    fn observe(&mut self, survey: bool) -> Result<Observation, Error> {
        let started = Instant::now();
        let mut announced = false;
        loop {
            match self.observe_once(survey) {
                Ok(mut observation) => {
                    // The person's own clock beside UTC: a run that writes a time for them read it from a clock tool,
                    // a step of its own, twice in one run.
                    if let Ok(started) = self
                        .started
                        .format(&time::format_description::well_known::Rfc3339)
                        && let Ok(now) = time::OffsetDateTime::now_utc()
                            .format(&time::format_description::well_known::Rfc3339)
                        && let Ok(local) = crate::window::local_now()
                            .format(&time::format_description::well_known::Rfc3339)
                    {
                        observation.notes.push(format!(
                            "Run started at {started}. Current observation at {now} ({local} on the person's clock)."
                        ));
                    }
                    self.observation = Some((observation.url.clone(), observation.viewport));
                    if self.tabs {
                        observation.tabs = serde_json::from_value(
                            self.port
                                .tabs()
                                .map_err(|error| browser_error(error.into()))?,
                        )
                        .map_err(|error| browser_error(error.to_string()))?;
                    }
                    observation.pages_read = std::mem::take(&mut self.pages_read);
                    // The page may show what was typed on it: the model is told none of it.
                    self.kit.secrets.scrub(&mut observation);
                    self.port.looked();
                    return Ok(observation);
                }
                Err(ObservationError::LoadFailed(reason)) => {
                    return Err(browser_error(phrase(
                        "Chromium could not open the page ({}).",
                        &[&reason],
                    )));
                }
                Err(ObservationError::Retry(error))
                    if started.elapsed() >= Duration::from_secs(20) =>
                {
                    return Err(browser_error(phrase(
                        "Timed out waiting for a readable page. {}",
                        &[&error],
                    )));
                }
                Err(ObservationError::Retry(_)) => {}
            }
            if !announced && started.elapsed() >= Duration::from_secs(1) {
                self.event(Event::Told(Told::Progress(
                    t("Waiting for the page to load").into(),
                )));
                announced = true;
            }
            self.wait(Duration::from_millis(250))
                .map_err(browser_error)?;
        }
    }

    fn act(&mut self, actions: &[Action]) -> Result<Vec<ActionResult>, Error> {
        let mut results = Vec::with_capacity(actions.len());
        let mut fresh_look = false;
        let mut layout_changed = false;
        // Why an action that types a private detail the run was not handed was not run: nothing
        // after it runs either.
        let mut stopped: Option<String> = None;
        if !actions.is_empty() {
            self.hold_pickers();
        }
        for action in actions {
            self.check().map_err(browser_error)?;
            let mut result = ActionResult {
                id: action.id.clone(),
                ..ActionResult::default()
            };
            if let Some(why) = &stopped {
                result.error = format!("not run: {why}");
                results.push(result);
                continue;
            }
            if self.read_only && changes_page(&action.kind) {
                result.error = READ_ONLY.into();
                results.push(result);
                continue;
            }
            // A scheduled task's run does alone only what the policy lets it.
            match self.gate_action(action) {
                Ok(None) => {}
                Ok(Some(error)) => {
                    result.error = error;
                    results.push(result);
                    continue;
                }
                Err(error) => return Err(browser_error(error)),
            }
            if let Some(why) = self.missing_detail(action) {
                result.error.clone_from(&why);
                stopped = Some(why);
                results.push(result);
                continue;
            }
            if action.hold_on_change
                && !fresh_look
                && !layout_changed
                && self.ready
                && let Ok(state) = self.measured()
            {
                layout_changed = state["revision"]
                    .as_u64()
                    .is_some_and(|revision| revision != self.layout_revision);
            }
            if layout_changed {
                result.held = true;
                result.effect = "The page controls changed since the last look.".into();
            } else if fresh_look {
                result.skipped = true;
                result.error = "A fresh look is needed before any more actions.".into();
            } else {
                let label = match &action.kind {
                    Kind::Navigate { .. } => t("Opening a page"),
                    Kind::Back => t("Going back"),
                    Kind::Forward => t("Going forward"),
                    Kind::Reload { .. } => t("Reloading"),
                    Kind::Stop => t("Stopping"),
                    Kind::Find { .. } => t("Finding in the page"),
                    Kind::Eval { .. } => t("Using the signed-in session"),
                    Kind::Scroll { .. } => t("Scrolling"),
                    Kind::Type { .. } => t("Typing into the page"),
                    Kind::Key { .. } => t("Using the keyboard"),
                    Kind::Wait { .. } => t("Waiting for the page"),
                    Kind::Search { .. } => t("Opening search results"),
                    Kind::Read => t("Reading the page"),
                    Kind::ReadPages { .. } => t("Reading the page"),
                    Kind::Paste { .. } => t("Typing into the page"),
                    Kind::Choose { .. } => t("Choosing an option"),
                    Kind::Upload { .. } => t("Attaching a file"),
                    Kind::Drag { .. } => t("Dragging"),
                    Kind::Hover { .. } => t("Moving the pointer"),
                    _ => t("Interacting with the page"),
                };
                self.event(Event::Told(Told::Action(
                    if action.label.is_empty() || matches!(action.kind, Kind::Type { .. }) {
                        label.into()
                    } else {
                        format!("{label} · {}", action.label)
                    },
                )));
                let started = Instant::now();
                match self.act_one(action) {
                    Ok(detail) => {
                        result.ok = true;
                        result.detail = detail;
                        if may_open_picker(&action.kind) && self.opened_picker() {
                            result.opened = Some(Opened::FilePicker);
                        }
                    }
                    Err(error) => {
                        result.unreached = error == "No editable field has focus.";
                        result.error = error;
                    }
                }
                result.ms = started.elapsed().as_millis() as u64;
                fresh_look = !result.ok
                    || action.kind.is_tab()
                    || action.kind.needs_fresh_look()
                    || matches!(
                        action.kind,
                        Kind::Navigate { .. }
                            | Kind::Back
                            | Kind::Forward
                            | Kind::Reload { .. }
                            | Kind::Eval { .. }
                            | Kind::Search { .. }
                    );
            }
            results.push(result);
        }
        self.kit.secrets.scrub_results(&mut results);
        Ok(results)
    }
}
