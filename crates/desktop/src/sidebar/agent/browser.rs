mod actions;
mod markdown;
mod profile;
mod research;
mod run_port;
mod unattended;
mod vault;

pub(crate) use unattended::{Gate, Request};

use std::{
    io::Cursor,
    sync::{
        Arc, Mutex,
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
    observe::{ActionResult, Observation, Opened, SurveyScreen, Viewport},
    page::{PageMap, PageNode},
    ports::{Browser, Error, ErrorKind},
};

use super::{Event, Told, input, search};
use crate::{locale::t, vault::Kit};

/// What a page request that got no answer in time ends with.
const NO_ANSWER: &str = "Chromium did not answer the page request.";
/// How long a look waits for its picture. A capture takes a fraction of a second; one that does
/// not come (a page that presents no frame) leaves the look with the page map only, after this
/// wait rather than the ten seconds a page request is given.
const PICTURE_WAIT: Duration = Duration::from_secs(4);
/// How long the run asks for no picture after one that did not come, so that a page that presents
/// no frame does not cost every look that wait.
const PICTURE_PAUSE: Duration = Duration::from_secs(30);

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
    tabs: bool,
    pages_read: Vec<sid_harness::observe::ReadPage>,
    started: time::OffsetDateTime,
    pub(super) survey_focus: Vec<f64>,
    /// What the run was handed of the person's vault.
    kit: Kit,
    /// Whether the page's file pickers are held back.
    holding: bool,
    /// The person chose Read only: actions that would change a page are not run.
    read_only: bool,
    /// A scheduled task's run is held to a gate: what it may do alone, and what waits for the owner.
    gate: Option<Gate>,
    /// Until when no picture is asked for, after one that did not come (`PICTURE_PAUSE`).
    pictures_paused: Mutex<Option<Instant>>,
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
            tabs: false,
            pages_read: Vec::new(),
            started: time::OffsetDateTime::now_utc(),
            survey_focus: Vec::new(),
            kit: Kit::default(),
            holding: false,
            read_only: false,
            gate: None,
            pictures_paused: Mutex::new(None),
        }
    }

    pub(super) fn with_tabs(mut self, tabs: bool) -> Self {
        self.tabs = tabs;
        self
    }

    fn reset_page(&mut self) {
        self.world = None;
        self.observation = None;
        self.last_cursor = None;
        self.last_document = None;
        self.waiting_for_document = false;
        self.layout_revision = 0;
    }

    /// Runs only actions that read: no click, typing, key, choice, drag or upload.
    pub(super) fn reading_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub(super) fn event(&self, event: Event) {
        let _ = self.events.send(event);
    }

    pub(super) fn check(&self) -> Result<(), String> {
        self.wait_for_unpause().map(|_| ())
    }

    fn wait_for_unpause(&self) -> Result<Duration, String> {
        let started = Instant::now();
        loop {
            if self.cancelled.load(Ordering::Acquire) {
                return Err("Stopped.".into());
            }
            if self
                .gate
                .as_ref()
                .is_none_or(|gate| !gate.paused.load(Ordering::Acquire))
            {
                return Ok(started.elapsed());
            }
            thread::sleep(Duration::from_millis(40));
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
        self.call_for(send, Duration::from_secs(10))
    }

    /// [`Self::call`], waiting up to `wait` for the answer: a request over the network takes longer
    /// than a page.
    fn call_for(&self, send: impl FnOnce(Sender<PageReply>) -> Event, wait: Duration) -> PageReply {
        self.check()?;
        let (reply, result) = mpsc::channel();
        self.events
            .send(send(reply))
            .map_err(|_| "The browser window closed.".to_owned())?;
        let mut deadline = Instant::now() + wait;
        loop {
            deadline += self.wait_for_unpause()?;
            match result.recv_timeout(Duration::from_millis(40)) {
                Ok(result) => return result,
                Err(RecvTimeoutError::Timeout) if Instant::now() < deadline => {}
                Err(_) => return Err(NO_ANSWER.into()),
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

    /// Opens `url` in the run's tab.
    pub(super) fn open(&mut self, url: &str) -> Result<(), Error> {
        let action = Action::new(
            "open",
            Kind::Navigate {
                url: url.to_owned(),
            },
        );
        match self.act(std::slice::from_ref(&action))?.first() {
            Some(result) if !result.ok => Err(Error::new(ErrorKind::Browser, result.error.clone())),
            _ => Ok(()),
        }
    }

    /// Whether the run's tab already shows `url`.
    pub(super) fn shows(&self, url: &str) -> bool {
        self.frame().is_ok_and(|frame| {
            frame["frameTree"]["frame"]["url"]
                .as_str()
                .is_some_and(|shown| search::same_page(shown, url))
        })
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
        let paused = self.pictures_paused.lock().ok().and_then(|until| *until);
        if paused.is_some_and(|until| Instant::now() < until) {
            return Err("The page gave no picture a moment ago.".into());
        }
        let value = self
            .call_for(
                |reply| Event::Page(PageRequest::Screenshot, reply),
                PICTURE_WAIT,
            )
            .inspect_err(|error| {
                if error == NO_ANSWER
                    && let Ok(mut until) = self.pictures_paused.lock()
                {
                    *until = Some(Instant::now() + PICTURE_PAUSE);
                }
            })?;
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
                    return Err(t("The page navigated during the survey.").into());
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
                return Err(t("Waiting for Chromium to commit the navigation.").into());
            }
            if web_address(&observation.url).is_none() {
                return Err(t("Sid needs a regular web page to continue.").into());
            }
            if observation.url == NEW_TAB
                || observation.load.as_ref().is_some_and(|load| !load.drawn)
            {
                return Err(t("The page is still loading.").into());
            }
            let viewport = observation.viewport;
            if !viewport.has_size() {
                return Err(t("Chromium reported an empty viewport.").into());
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
                return Err(t("The page changed during observation.").into());
            }
            self.fill_browser(&mut observation);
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
}
