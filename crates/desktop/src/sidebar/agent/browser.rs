use std::{
    io::Cursor,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};

use browser_core::{NEW_TAB, NavigationCommand, web_address};
use engine_cef::{PageReply, PageRequest};
use serde_json::{Value, json};
use sid_harness::{
    action::{Action, Kind},
    base64::{Engine as _, engine::general_purpose::STANDARD},
    image::{self, GenericImageView as _},
    observe::{ActionResult, Observation, SurveyScreen, Viewport},
    page::{PageMap, PageNode},
    ports::{Browser, Error, ErrorKind},
};

use super::{Event, input};

enum ObservationError {
    Retry(String),
    LoadFailed(String),
}

impl From<String> for ObservationError {
    fn from(error: String) -> Self {
        Self::Retry(error)
    }
}

pub(super) struct TabBrowser {
    events: Sender<Event>,
    cancelled: Arc<AtomicBool>,
    world: Option<i64>,
    last_cursor: Option<(f64, f64)>,
    observation: Option<(String, Viewport)>,
    last_document: Option<(String, String)>,
    waiting_for_document: bool,
    layout_revision: u64,
    pub(super) survey_focus: Vec<f64>,
}

impl TabBrowser {
    pub(super) fn new(events: Sender<Event>, cancelled: Arc<AtomicBool>) -> Self {
        Self {
            events,
            cancelled,
            world: None,
            last_cursor: None,
            observation: None,
            last_document: None,
            waiting_for_document: false,
            layout_revision: 0,
            survey_focus: Vec::new(),
        }
    }

    pub(super) fn event(&self, event: Event) {
        let _ = self.events.send(event);
    }

    pub(super) fn check(&self) -> Result<(), String> {
        if self.cancelled.load(Ordering::Acquire) {
            Err("Stopped.".into())
        } else {
            Ok(())
        }
    }

    pub(super) fn wait(&self, duration: Duration) -> Result<(), String> {
        let deadline = Instant::now() + duration;
        while Instant::now() < deadline {
            self.check()?;
            thread::sleep(
                deadline
                    .saturating_duration_since(Instant::now())
                    .min(Duration::from_millis(40)),
            );
        }
        self.check()
    }

    fn call(&self, send: impl FnOnce(Sender<PageReply>) -> Event) -> PageReply {
        self.check()?;
        let (reply, result) = mpsc::channel();
        self.events
            .send(send(reply))
            .map_err(|_| "The browser window closed.".to_owned())?;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            self.check()?;
            match result.recv_timeout(Duration::from_millis(40)) {
                Ok(result) => return result,
                Err(RecvTimeoutError::Timeout) if Instant::now() < deadline => {}
                Err(_) => return Err("Chromium did not answer the page request.".into()),
            }
        }
    }

    fn page(&self, request: PageRequest) -> PageReply {
        self.call(|reply| Event::Page(request, reply))
    }

    fn evaluate(&self, request: PageRequest) -> PageReply {
        let result = self.page(request)?;
        result
            .pointer("/result/value")
            .cloned()
            .ok_or_else(|| "The page observation was unavailable.".into())
    }

    fn world(&self) -> Result<i64, String> {
        self.world
            .ok_or_else(|| "Open a website before using page controls.".into())
    }

    fn frame(&self) -> PageReply {
        self.page(PageRequest::Frame)
    }

    fn open_world(&mut self, frame: Value) -> Result<i64, String> {
        let id = frame
            .pointer("/frameTree/frame/id")
            .and_then(Value::as_str)
            .ok_or_else(|| "Chromium reported no main frame.".to_owned())?;
        let context = self.page(PageRequest::World(id.to_owned()))?;
        let world = context["executionContextId"]
            .as_i64()
            .ok_or_else(|| "Chromium could not inspect the current page.".to_owned())?;
        self.world = Some(world);
        self.event(Event::CursorWorld(world));
        Ok(world)
    }

    pub(super) fn hide_cursor(&self) {
        if let Some(world) = self.world {
            let _ = self.page(PageRequest::Cursor(world, None));
        }
    }

    fn move_cursor(&mut self, x: f64, y: f64, click: bool) {
        if let Some(world) = self.world {
            self.last_cursor = Some((x, y));
            let _ = self.page(PageRequest::Cursor(world, Some((x, y, click))));
        }
    }

    fn capture(&self, viewport: Viewport) -> Result<String, String> {
        let value = self.page(PageRequest::Screenshot)?;
        let data = value["data"]
            .as_str()
            .ok_or_else(|| "Chromium returned an empty screenshot.".to_owned())?;
        let bytes = STANDARD.decode(data).map_err(|error| error.to_string())?;
        let picture = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg)
            .map_err(|error| error.to_string())?;
        if picture.dimensions() == (viewport.width, viewport.height) {
            return Ok(format!("data:image/jpeg;base64,{data}"));
        }
        // CDP input and DOM coordinates use CSS pixels even when the surface is HiDPI.
        let picture = picture.resize_exact(
            viewport.width,
            viewport.height,
            image::imageops::FilterType::Triangle,
        );
        let mut output = Cursor::new(Vec::new());
        picture
            .write_to(&mut output, image::ImageFormat::Jpeg)
            .map_err(|error| error.to_string())?;
        Ok(format!(
            "data:image/jpeg;base64,{}",
            STANDARD.encode(output.into_inner())
        ))
    }

    fn capture_survey(&self, base: &Observation, world: i64) -> Result<Vec<SurveyScreen>, String> {
        let viewport = base.viewport;
        let last = (viewport.page_height - f64::from(viewport.height)).max(0.);
        let stride = f64::from(viewport.height) * 0.8;
        let mut positions: Vec<_> = self
            .survey_focus
            .iter()
            .filter(|value| value.is_finite())
            .map(|y| (*y - stride / 2.).clamp(0., last))
            .take(4)
            .collect();
        positions.extend((0..8).map(|index| (f64::from(index) * stride).min(last)));
        positions.sort_by(f64::total_cmp);
        positions.dedup_by(|a, b| (*a - *b).abs() < 8.);
        let mut screens = Vec::new();
        let result = (|| {
            for y in positions {
                let screenshot =
                    if (y - viewport.scroll_y).abs() < 8. && !base.screenshot.is_empty() {
                        base.screenshot.clone()
                    } else {
                        self.scroll(world, viewport.scroll_x, y, true, None)?;
                        self.wait(Duration::from_millis(70))?;
                        self.capture(viewport)?
                    };
                let position = self.evaluate(PageRequest::Measure(world))?;
                if position["url"].as_str() != Some(base.url.as_str()) {
                    return Err("The page navigated during the survey.".into());
                }
                screens.push(SurveyScreen {
                    screenshot,
                    scroll_y: position["viewport"]["scrollY"].as_f64().unwrap_or(y),
                });
            }
            Ok(screens)
        })();
        let _ = self.scroll(world, viewport.scroll_x, viewport.scroll_y, true, None);
        result
    }

    fn observe_once(&mut self, survey: bool) -> Result<Observation, ObservationError> {
        self.hide_cursor();
        let frame = self.frame()?;
        if let Some(reason) = frame["loadFailure"].as_str() {
            return Err(ObservationError::LoadFailed(reason.to_owned()));
        }
        if frame.get("startPage").is_some() {
            self.world = None;
            self.last_cursor = None;
            self.last_document = None;
            self.waiting_for_document = false;
            let viewport = Viewport {
                width: 800,
                height: 600,
                page_width: 800.,
                page_height: 600.,
                ..Viewport::default()
            };
            return Ok(Observation {
                url: NEW_TAB.into(),
                title: "Sid start page".into(),
                viewport,
                page: Some(PageMap { nodes: vec![
                    PageNode { id: 1, role: "heading".into(), name: "Sid start page".into(),
                        x: 10., y: 10., w: 250., h: 30., ..PageNode::default() },
                    PageNode { id: 2, role: "text".into(),
                        name: "This is a new tab. Navigate to a website or to a web search for the user’s request.".into(),
                        x: 10., y: 45., w: 450., h: 30., ..PageNode::default() },
                ] }),
                ..Observation::default()
            });
        }
        let loader = frame["frameTree"]["frame"]["loaderId"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        let world = self.open_world(frame)?;
        let result: Result<Observation, String> = (|| {
            let snapshot = self.evaluate(PageRequest::Snapshot(world))?;
            self.layout_revision = snapshot["revision"].as_u64().unwrap_or_default();
            let mut observation: Observation =
                serde_json::from_value(snapshot).map_err(|err| err.to_string())?;
            if self.waiting_for_document
                && self
                    .last_document
                    .as_ref()
                    .is_some_and(|(previous_loader, url)| {
                        *previous_loader == loader && *url == observation.url
                    })
            {
                return Err("Waiting for Chromium to commit the navigation.".into());
            }
            if web_address(&observation.url).is_none() {
                return Err("Sid needs a regular web page to continue.".into());
            }
            if observation.url == NEW_TAB
                || observation.load.as_ref().is_some_and(|load| !load.drawn)
            {
                return Err("The page is still loading.".into());
            }
            let viewport = observation.viewport;
            if !viewport.has_size() {
                return Err("Chromium reported an empty viewport.".into());
            }
            if let Ok(screenshot) = self.capture(viewport) {
                observation.screenshot = screenshot;
                if survey {
                    observation.survey = self.capture_survey(&observation, world)?;
                }
            } else {
                observation
                    .notes
                    .push("Chromium could only provide the page map for this look.".into());
            }
            let after = self.evaluate(PageRequest::Measure(world))?;
            if after["url"].as_str() != Some(observation.url.as_str())
                || after["viewport"]["width"].as_u64() != Some(u64::from(viewport.width))
                || after["viewport"]["height"].as_u64() != Some(u64::from(viewport.height))
            {
                return Err("The page changed during observation.".into());
            }
            Ok(observation)
        })();
        if let Ok(look) = &result {
            self.last_document = Some((loader, look.url.clone()));
            self.waiting_for_document = false;
            let w = f64::from(look.viewport.width);
            let h = f64::from(look.viewport.height);
            let (x, y) = self.last_cursor.unwrap_or((w - 38., h - 42.));
            self.move_cursor(
                x.clamp(0., (w - 1.).max(0.)),
                y.clamp(0., (h - 1.).max(0.)),
                false,
            );
        }
        result.map_err(ObservationError::Retry)
    }

    fn measured(&self, world: i64) -> PageReply {
        let state = self.evaluate(PageRequest::Measure(world))?;
        if let Some((url, viewport)) = &self.observation
            && (state["url"].as_str() != Some(url.as_str())
                || state["viewport"]["width"].as_u64() != Some(u64::from(viewport.width))
                || state["viewport"]["height"].as_u64() != Some(u64::from(viewport.height)))
        {
            return Err("The tab changed after Sid looked. A fresh observation is needed.".into());
        }
        Ok(state)
    }

    fn scroll(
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

    fn point(
        &self,
        action: &Action,
        world: i64,
        fallback: (f64, f64),
    ) -> Result<(f64, f64), String> {
        if let Some(target) = &action.target {
            let point = self.evaluate(PageRequest::Target(world, target.id, true))?;
            if let (Some(x), Some(y)) = (point["x"].as_f64(), point["y"].as_f64()) {
                let role = point["role"].as_str().unwrap_or_default();
                let name = point["name"].as_str().unwrap_or_default();
                if role == target.role && (target.name.is_empty() || name == target.name) {
                    return self.in_viewport(x, y);
                }
            }
            // "seen" entries come from a picture and have no live DOM node.
            if target.role != "seen" {
                return Err("The control moved, changed, or is covered.".into());
            }
        }
        self.in_viewport(fallback.0, fallback.1)
    }

    fn click(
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
        match &action.kind {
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
                text,
                secret: false,
                vault: None,
            } => {
                if state["editable"].as_bool() != Some(true) {
                    return Err("No editable field has focus.".into());
                }
                self.page(PageRequest::Type(text.clone()))?;
            }
            Kind::Type { .. } => {
                return Err("Ask the person to enter private credentials on the page.".into());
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
                let text = self.evaluate(PageRequest::Read(world, target.id))?;
                return text
                    .as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| "The text is no longer on the page.".into());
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
                Ok(observation) => {
                    self.observation = Some((observation.url.clone(), observation.viewport));
                    self.event(Event::Observed);
                    return Ok(observation);
                }
                Err(ObservationError::LoadFailed(reason)) => {
                    return Err(browser_error(format!(
                        "Chromium could not open the page ({reason})."
                    )));
                }
                Err(ObservationError::Retry(error))
                    if started.elapsed() >= Duration::from_secs(20) =>
                {
                    return Err(browser_error(format!(
                        "Timed out waiting for a readable page. {error}"
                    )));
                }
                Err(ObservationError::Retry(_)) => {}
            }
            if !announced && started.elapsed() >= Duration::from_secs(1) {
                self.event(Event::Progress("Waiting for the page to load".into()));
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
        for action in actions {
            self.check().map_err(browser_error)?;
            let mut result = ActionResult {
                id: action.id.clone(),
                ..ActionResult::default()
            };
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
                    Kind::Navigate { .. } => "Opening a page",
                    Kind::Back => "Going back",
                    Kind::Scroll { .. } => "Scrolling",
                    Kind::Type { .. } => "Typing into the page",
                    Kind::Key { .. } => "Using the keyboard",
                    Kind::Wait { .. } => "Waiting for the page",
                    Kind::Search { .. } => "Opening search results",
                    Kind::Read => "Reading the page",
                    Kind::Choose { .. } => "Choosing an option",
                    Kind::Drag { .. } => "Dragging",
                    Kind::Hover { .. } => "Moving the pointer",
                    _ => "Interacting with the page",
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
                    }
                    Err(error) => {
                        result.unreached = error == "No editable field has focus.";
                        result.error = error;
                    }
                }
                result.ms = started.elapsed().as_millis() as u64;
                fresh_look = !result.ok
                    || matches!(
                        action.kind,
                        Kind::Navigate { .. } | Kind::Back | Kind::Search { .. }
                    );
            }
            results.push(result);
        }
        Ok(results)
    }
}

fn browser_error(message: String) -> Error {
    Error::new(ErrorKind::Browser, message)
}
