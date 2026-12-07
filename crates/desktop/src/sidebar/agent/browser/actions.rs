use crate::locale::phrase;

use super::*;

impl TabBrowser {
    pub(super) fn scroll(
        &self,
        world: i64,
        x: f64,
        y: f64,
        absolute: bool,
        id: Option<u32>,
    ) -> Result<(), String> {
        if !x.is_finite() || !y.is_finite() {
            return Err("The requested scroll position is invalid.".into());
        }
        let result = self.evaluate(PageRequest::Scroll(world, json!([x, y, absolute, id])))?;
        if result.as_bool() != Some(true) {
            return Err("The scroll target is no longer on the page.".into());
        }
        Ok(())
    }

    fn mouse(
        &self,
        kind: &str,
        point: (f64, f64),
        button: &str,
        held: u8,
        count: u8,
        modifiers: u8,
    ) -> Result<(), String> {
        let (x, y) = point;
        self.page(PageRequest::Mouse(
            json!({ "type": kind, "x": x, "y": y, "button": button,
            "buttons": held, "clickCount": count, "modifiers": modifiers }),
        ))?;
        Ok(())
    }

    fn in_viewport(&self, x: f64, y: f64) -> Result<(f64, f64), String> {
        let viewport = self
            .observation
            .as_ref()
            .map(|(_, viewport)| *viewport)
            .unwrap_or_default();
        if (0.0..f64::from(viewport.width)).contains(&x)
            && (0.0..f64::from(viewport.height)).contains(&y)
        {
            Ok((x, y))
        } else {
            Err("The action is outside the current viewport.".into())
        }
    }

    pub(super) fn point(
        &self,
        action: &Action,
        world: i64,
        fallback: (f64, f64),
    ) -> Result<(f64, f64), String> {
        if let Some(target) = &action.target {
            let point = self.evaluate(PageRequest::Target(world, target.id, true))?;
            let role = point["role"].as_str().unwrap_or_default();
            let name = point["name"].as_str().unwrap_or_default();
            if role == target.role && (target.name.is_empty() || name == target.name) {
                if let (Some(x), Some(y)) = (point["x"].as_f64(), point["y"].as_f64()) {
                    return self.in_viewport(x, y);
                }
                if point["covered"].as_bool() == Some(true) {
                    if role == "link"
                        && !name.is_empty()
                        && matches!(&action.kind, Kind::Click { modifiers, .. } if modifiers.is_empty())
                        && !action.commits
                        && action.commit == sid_harness::action::Commit::None
                        && let Some(href) = point["href"]
                            .as_str()
                            .filter(|href| href.len() <= 2048)
                            .and_then(web_address)
                    {
                        return Err(format!(
                            "The link is covered on the live page. Its verified destination is {href:?}. If the task only needs to read that page, open this address directly. Otherwise uncover the control first."
                        ));
                    }
                    return Err("The control is covered on the live page. Scroll to uncover it or use a different control.".into());
                }
            }
            // "seen" entries come from a picture and have no live DOM node.
            if target.role != "seen" {
                return Err("The control moved, changed, or is covered.".into());
            }
        }
        self.in_viewport(fallback.0, fallback.1)
    }

    pub(super) fn click(
        &mut self,
        world: i64,
        point: (f64, f64),
        button: &str,
        clicks: u8,
        mods: u8,
    ) -> Result<(), String> {
        self.move_cursor(point.0, point.1, false);
        self.wait(Duration::from_millis(165))?;
        self.measured(world)?;
        self.mouse("mouseMoved", point, "none", 0, 0, mods)?;
        let held = if button == "right" { 2 } else { 1 };
        for count in 1..=clicks {
            self.mouse("mousePressed", point, button, held, count, mods)?;
            self.mouse("mouseReleased", point, button, 0, count, mods)?;
        }
        self.move_cursor(point.0, point.1, true);
        Ok(())
    }

    fn act_one(&mut self, action: &Action) -> Result<String, String> {
        if action.kind.is_tab() {
            if !self.tabs {
                return Err("Tab actions are unavailable in this run.".into());
            }
            self.release_pickers();
            self.hide_cursor();
            let result = self.call(|reply| Event::TabAction(action.kind.clone(), reply))?;
            if result["switched"].as_bool() == Some(true) {
                self.reset_page();
            }
            return Ok(String::new());
        }
        match &action.kind {
            Kind::ReadPages { urls } => return self.read_pages(urls),
            Kind::Wait { ms } => {
                self.wait(Duration::from_millis((*ms).min(10_000)))?;
                return Ok(String::new());
            }
            Kind::Navigate { url } => {
                let url = web_address(url)
                    .filter(|url| url != NEW_TAB)
                    .ok_or_else(|| "Sid can navigate to HTTP and HTTPS addresses.".to_owned())?;
                if self
                    .observation
                    .as_ref()
                    .is_some_and(|(current, _)| *current == url)
                {
                    return Ok(String::new());
                }
                self.call(|reply| Event::Navigate(NavigationCommand::Load(url), reply))?;
                self.waiting_for_document = true;
                self.wait(Duration::from_millis(450))?;
                return Ok(String::new());
            }
            Kind::Back => {
                self.call(|reply| Event::Navigate(NavigationCommand::Back, reply))?;
                self.waiting_for_document = true;
                self.wait(Duration::from_millis(320))?;
                return Ok(String::new());
            }
            Kind::Search { query } => {
                let mut url = url::Url::parse("https://www.google.com/search")
                    .map_err(|err| err.to_string())?;
                url.query_pairs_mut().append_pair("q", query);
                let url = url.to_string();
                if self
                    .observation
                    .as_ref()
                    .is_some_and(|(current, _)| *current == url)
                {
                    return Ok(String::new());
                }
                self.call(|reply| Event::Navigate(NavigationCommand::Load(url), reply))?;
                self.waiting_for_document = true;
                self.wait(Duration::from_millis(450))?;
                return Ok("Opened the search results in this tab.".into());
            }
            _ => {}
        }
        let world = self.world()?;
        let state = self.measured(world)?;
        if action.point().is_some()
            && action.target.is_none()
            && action.scroll_to.is_none()
            && let Some((_, viewport)) = self.observation.as_ref()
            && let Ok(current) = serde_json::from_value::<Viewport>(state["viewport"].clone())
            && ((current.scroll_y - viewport.scroll_y).abs() > 2.
                || (current.scroll_x - viewport.scroll_x).abs() > 2.)
        {
            return Err(
                "The page scrolled after Sid looked. A fresh observation is needed.".into(),
            );
        }
        if let Some(y) = action.scroll_to {
            self.scroll(
                world,
                state["viewport"]["scrollX"].as_f64().unwrap_or(0.),
                y,
                true,
                None,
            )?;
            self.wait(Duration::from_millis(70))?;
        }
        match &action.kind {
            Kind::Click { x, y, modifiers }
            | Kind::DoubleClick { x, y, modifiers }
            | Kind::TripleClick { x, y, modifiers }
            | Kind::RightClick { x, y, modifiers } => {
                let point = self.point(action, world, (*x, *y))?;
                let (button, clicks) = match action.kind {
                    Kind::RightClick { .. } => ("right", 1),
                    Kind::DoubleClick { .. } => ("left", 2),
                    Kind::TripleClick { .. } => ("left", 3),
                    _ => ("left", 1),
                };
                self.click(world, point, button, clicks, input::modifiers(modifiers))?;
            }
            Kind::Hover { x, y, modifiers } => {
                let point = self.point(action, world, (*x, *y))?;
                self.move_cursor(point.0, point.1, false);
                self.mouse(
                    "mouseMoved",
                    point,
                    "none",
                    0,
                    0,
                    input::modifiers(modifiers),
                )?;
            }
            Kind::Drag { path, modifiers } => {
                let path: Vec<_> = path
                    .iter()
                    .map(|point| self.in_viewport(point.x, point.y))
                    .collect::<Result<_, _>>()?;
                let (first, rest) = path
                    .split_first()
                    .filter(|(_, rest)| !rest.is_empty())
                    .ok_or_else(|| "A drag needs a start and end point.".to_owned())?;
                let mods = input::modifiers(modifiers);
                self.move_cursor(first.0, first.1, false);
                self.wait(Duration::from_millis(165))?;
                self.measured(world)?;
                self.mouse("mouseMoved", *first, "none", 0, 0, mods)?;
                self.mouse("mousePressed", *first, "left", 1, 1, mods)?;
                let mut last = *first;
                let movement = rest.iter().try_for_each(|&point| {
                    self.move_cursor(point.0, point.1, false);
                    self.mouse("mouseMoved", point, "left", 1, 0, mods)?;
                    last = point;
                    Ok::<_, String>(())
                });
                let release = self.mouse("mouseReleased", last, "left", 0, 1, mods);
                movement.and(release)?;
            }
            Kind::Type {
                vault: Some(key), ..
            } => self.type_detail(key, &state)?,
            Kind::Type { text, secret, .. } => self.type_text(text, *secret, &state)?,
            Kind::Paste {
                text,
                table,
                replace,
            } => {
                if !self.tabs || (*replace && action.target.is_none()) {
                    return Err("This insertion needs an available editor and a target when replacing text.".into());
                }
                if let Some(target) = &action.target {
                    let point = self.point(action, world, (0.0, 0.0))?;
                    if target.role == "seen" {
                        return Err("Use an editor identified by the page map.".into());
                    }
                    self.click(world, point, "left", 1, 0)?;
                }
                let inserted = self.evaluate(PageRequest::Paste(
                    world,
                    json!({
                        "target": action.target, "text": text, "table": table, "replace": replace
                    }),
                ))?;
                if inserted["ok"].as_bool() != Some(true) {
                    return Err(inserted["error"]
                        .as_str()
                        .unwrap_or("The insertion could not be verified.")
                        .to_owned());
                }
                return Ok("The browser verified the inserted content in the editor.".into());
            }
            Kind::Upload { x, y, resource, .. } => {
                return self.upload(action, world, resource, (*x, *y));
            }
            Kind::Key { keys } => {
                for chord in keys.split_whitespace() {
                    let mut params = input::key(chord)?;
                    self.page(PageRequest::Key(params.clone()))?;
                    params["type"] = json!("keyUp");
                    params["text"] = json!("");
                    if let Some(map) = params.as_object_mut() {
                        map.remove("commands");
                    }
                    self.page(PageRequest::Key(params))?;
                }
            }
            Kind::Scroll {
                x,
                y,
                dx,
                dy,
                to,
                node,
            } => {
                let node = node.as_ref().map(|target| target.id);
                if let Some(top) = to {
                    self.scroll(
                        world,
                        state["viewport"]["scrollX"].as_f64().unwrap_or(0.),
                        *top,
                        true,
                        node,
                    )?;
                } else if let (None, Some(x), Some(y)) = (node, *x, *y) {
                    let (x, y) = self.in_viewport(x, y)?;
                    self.move_cursor(x, y, false);
                    self.page(PageRequest::Mouse(json!({
                        "type": "mouseWheel", "x": x, "y": y, "deltaX": dx, "deltaY": dy
                    })))?;
                } else {
                    self.scroll(world, *dx, *dy, false, node)?;
                }
                self.wait(Duration::from_millis(130))?;
            }
            Kind::Read => {
                let target = action
                    .target
                    .as_ref()
                    .ok_or_else(|| "No target was provided to read.".to_owned())?;
                let read = self.evaluate(PageRequest::Read(world, target.id))?;
                let text = read.as_str().or_else(|| read["text"].as_str())
                    .ok_or_else(|| "The text is no longer on the page.".to_owned())?;
                return Ok(match read["href"].as_str().and_then(web_address) {
                    Some(url) => format!("{text} — destination {url}"),
                    None => text.to_owned(),
                });
            }
            Kind::Choose { option, .. } => {
                let result = self.evaluate(PageRequest::Choose(world, option.clone()))?;
                return result.as_str().map(str::to_owned).ok_or_else(|| "The focused native menu did not contain that option. For a custom menu, open it and click the option.".into());
            }
            _ => return Err("This action is unavailable in the current-tab Agent Panel.".into()),
        }
        Ok(String::new())
    }
}

impl Browser for TabBrowser {
    fn observe(&mut self, survey: bool) -> Result<Observation, Error> {
        let started = Instant::now();
        let mut announced = false;
        loop {
            match self.observe_once(survey) {
                Ok(mut observation) => {
                    if let Ok(started) = self
                        .started
                        .format(&time::format_description::well_known::Rfc3339)
                        && let Ok(now) = time::OffsetDateTime::now_utc()
                            .format(&time::format_description::well_known::Rfc3339)
                    {
                        observation.notes.push(format!(
                            "Run started at {started}. Current observation at {now}."
                        ));
                    }
                    self.observation = Some((observation.url.clone(), observation.viewport));
                    if self.tabs {
                        observation.tabs =
                            serde_json::from_value(self.call(Event::Tabs).map_err(browser_error)?)
                                .map_err(|error| browser_error(error.to_string()))?;
                    }
                    observation.pages_read = std::mem::take(&mut self.pages_read);
                    // The page may show what was typed on it: the model is told none of it.
                    self.kit.secrets.scrub(&mut observation);
                    self.event(Event::Observed);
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
                self.event(Event::Progress(t("Waiting for the page to load").into()));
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
                && let Some(world) = self.world
                && let Ok(state) = self.measured(world)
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
                self.event(Event::Action(
                    if action.label.is_empty() || matches!(action.kind, Kind::Type { .. }) {
                        label.into()
                    } else {
                        format!("{label} · {}", action.label)
                    },
                ));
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
                        Kind::Navigate { .. } | Kind::Back | Kind::Search { .. }
                    );
            }
            results.push(result);
        }
        self.kit.secrets.scrub_results(&mut results);
        Ok(results)
    }
}

/// Whether an action is one a page may answer by opening its file picker.
/// Why an action was not run in Read only mode.
const READ_ONLY: &str = "not run: the person set the agent to Read only, so it may read, scroll, open and search pages but not click, type, choose, drag or upload";

/// Whether an action could change a page or send something: Read only runs none of these.
pub(super) fn changes_page(kind: &Kind) -> bool {
    matches!(
        kind,
        Kind::Click { .. }
            | Kind::DoubleClick { .. }
            | Kind::TripleClick { .. }
            | Kind::RightClick { .. }
            | Kind::Drag { .. }
            | Kind::Type { .. }
            | Kind::Paste { .. }
            | Kind::Key { .. }
            | Kind::Upload { .. }
            | Kind::Choose { .. }
    )
}

fn may_open_picker(kind: &Kind) -> bool {
    matches!(
        kind,
        Kind::Click { .. }
            | Kind::DoubleClick { .. }
            | Kind::TripleClick { .. }
            | Kind::RightClick { .. }
            | Kind::Key { .. }
    )
}

fn browser_error(message: String) -> Error {
    Error::new(ErrorKind::Browser, message)
}

#[cfg(test)]
mod tests {
    use sid_harness::action::Kind;

    use super::changes_page;

    #[test]
    fn read_only_runs_reading_and_moving_but_no_keys() {
        assert!(changes_page(&Kind::Key {
            keys: "Enter".into()
        }));
        for reading in [
            Kind::Navigate {
                url: "https://example.org/".into(),
            },
            Kind::Back,
            Kind::Read,
            Kind::Search {
                query: "rust".into(),
            },
            Kind::Wait { ms: 10 },
        ] {
            assert!(!changes_page(&reading));
        }
    }
}
