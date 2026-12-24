//! The run's tab on Chromium as the harness's page (`sid_harness::browse::Page`, docs/agent-core.md
//! H3.2): each ask is the request the window answers on CEF (`PageRequest`, `Event`), with the
//! waits and the stop of the run (the harness's `Pace`). What a look and an action make of the
//! answers is the harness's (`sid_harness::browse::Tab`, H3.3 and H3.4).

use std::{
    collections::HashMap,
    sync::{
        Mutex,
        mpsc::{self, RecvTimeoutError, Sender},
    },
    time::{Duration, Instant},
};

use browser_core::NavigationCommand;
use engine_cef::{FileTarget, PageReply, PageRequest, SessionRequest};
use serde_json::{Value, json};
use sid_harness::{
    action::Kind,
    browse::{
        Asked, ChildFrame, Download, FileAsk, FileHandle, Frame, Input, MouseButton, MouseEvent, Navigation, Pace,
        Page, PageError, PageId, SessionFetch, Shot, SitePage,
    },
};

use super::{super::input, Event};

pub(in crate::sidebar::agent) mod downloads;
mod frames;
mod shot;

use frames::OtherFrame;

/// What a page request that got no answer in time ends with.
pub(super) const NO_ANSWER: &str = "Chromium did not answer the page request.";
/// How long a look waits for its picture. A capture takes a fraction of a second; one that does
/// not come (a page that presents no frame) leaves the look with the page map only, after this
/// wait rather than the ten seconds a page request is given.
const PICTURE_WAIT: Duration = Duration::from_secs(4);
/// How long a page is given to answer a request.
const PAGE_WAIT: Duration = Duration::from_secs(10);
/// How long a request of a script through Chromium may take: the network's, not a page's.
const FETCH_WAIT: Duration = Duration::from_secs(45);

/// The run's tab, and the pages it reads out of sight, as the window answers for them.
pub(super) struct CefPage {
    events: Sender<Event>,
    /// The run's stop, and what holds a scheduled run's browser while its owner is asked: each
    /// wait for an answer goes by it.
    pace: Pace,
    /// The isolated world the page script runs in, on each page: made afresh at each look.
    worlds: Mutex<HashMap<PageId, i64>>,
    /// The main frame each page showed last, which its world is made in, and the document in it.
    frames: Mutex<HashMap<PageId, (String, String)>>,
    /// The run's tab's frames of other origins, listed afresh at each look (`list_frames`).
    others: Mutex<HashMap<PageId, Vec<OtherFrame>>>,
    /// The frames of other origins in the page's own process that its frame tree showed last (`frames.rs`).
    inside: Mutex<HashMap<PageId, Vec<(String, String)>>>,
    /// Why Chromium would not attach the agent's session to the page's frames, the last time it was asked.
    attach_error: Mutex<Option<String>>,
}

impl CefPage {
    pub(super) fn new(events: Sender<Event>, pace: Pace) -> Self {
        Self {
            events,
            pace,
            worlds: Mutex::default(),
            frames: Mutex::default(),
            others: Mutex::default(),
            inside: Mutex::default(),
            attach_error: Mutex::default(),
        }
    }

    /// The run's pace: stopped, or held while a scheduled run's owner is asked.
    pub(super) fn pace(&self) -> &Pace {
        &self.pace
    }

    pub(super) fn event(&self, event: Event) {
        let _ = self.events.send(event);
    }

    fn call(&self, send: impl FnOnce(Sender<PageReply>) -> Event) -> PageReply {
        self.call_for(send, PAGE_WAIT)
    }

    /// [`Self::call`], waiting up to `wait` for the answer: a request over the network takes longer
    /// than a page.
    pub(super) fn call_for(&self, send: impl FnOnce(Sender<PageReply>) -> Event, wait: Duration) -> PageReply {
        self.pace.wait_for_unpause()?;
        let (reply, result) = mpsc::channel();
        self.events
            .send(send(reply))
            .map_err(|_| "The browser window closed.".to_owned())?;
        // The run goes on once it is answered: the window hears it now, not at its next tick.
        crate::window::bell::ring();
        let mut deadline = Instant::now() + wait;
        loop {
            deadline += self.pace.wait_for_unpause()?;
            match result.recv_timeout(Duration::from_millis(40)) {
                Ok(result) => return result,
                Err(RecvTimeoutError::Timeout) if Instant::now() < deadline => {}
                Err(_) => return Err(NO_ANSWER.into()),
            }
        }
    }

    fn ask(&self, page: PageId, request: PageRequest) -> PageReply {
        match page {
            PageId::Run => self.call(|reply| Event::Page(request, reply)),
            PageId::Research(index) => {
                self.call(|reply| Event::ResearchPage(index, request, reply))
            }
        }
    }

    /// The run's tab's frame as Chromium describes it, whole: a scheduled run's gate compares the
    /// document it approved with it (`unattended.rs`), which is no ask of the harness's.
    pub(super) fn frame_tree(&self) -> PageReply {
        self.ask(PageId::Run, PageRequest::Frame)
    }

    fn world(&self, page: PageId) -> Result<i64, String> {
        self.worlds
            .lock()
            .ok()
            .and_then(|worlds| worlds.get(&page).copied())
            .ok_or_else(|| "Open a website before using page controls.".into())
    }
}

/// A failed ask, in the window's words: a request no one answered in time is said to be so.
fn failed(message: String) -> PageError {
    if message == NO_ANSWER {
        PageError::no_answer(message)
    } else {
        PageError::new(message)
    }
}

/// Something the page asked the network for, as the window tells it (`PageRequest::Asked`).
fn asked(told: &Value) -> Asked {
    let ago = |name: &str| told[name].as_u64().map(Duration::from_millis);
    Asked {
        began: ago("began").unwrap_or_default(),
        ended: ago("ended"),
        leaves: told["leaves"] == true,
        stays: told["stays"] == true,
    }
}

impl Page for CefPage {
    fn frame(&self, page: PageId) -> Result<Frame, PageError> {
        let frame = self.ask(page, PageRequest::Frame).map_err(failed)?;
        let main = &frame["frameTree"]["frame"];
        let document = main["loaderId"].as_str().unwrap_or_default().to_owned();
        if let Ok(mut frames) = self.frames.lock() {
            match main["id"].as_str() {
                Some(id) => frames.insert(page, (id.to_owned(), document.clone())),
                None => frames.remove(&page),
            };
        }
        if page == PageId::Run
            && let Ok(mut inside) = self.inside.lock()
        {
            inside.insert(page, frames::of_other_origins(&frame["frameTree"]));
        }
        Ok(Frame {
            url: main["url"].as_str().unwrap_or_default().to_owned(),
            document,
            load_failure: frame["loadFailure"].as_str().map(str::to_owned),
            start_page: frame.get("startPage").is_some(),
        })
    }

    fn ready(&self, page: PageId) -> Result<(), PageError> {
        // The words the run's tab and a page read out of sight said of each, as before.
        let (no_frame, no_world) = match page {
            PageId::Run => (
                "Chromium reported no main frame.",
                "Chromium could not inspect the current page.",
            ),
            PageId::Research(_) => (
                "The document has no main frame yet.",
                "The document is not ready to read.",
            ),
        };
        let id = self
            .frames
            .lock()
            .ok()
            .and_then(|frames| frames.get(&page).map(|(id, _)| id.clone()))
            .ok_or_else(|| PageError::new(no_frame))?;
        let context = self.ask(page, PageRequest::World(id)).map_err(failed)?;
        let world = context["executionContextId"]
            .as_i64()
            .ok_or_else(|| PageError::new(no_world))?;
        if let Ok(mut worlds) = self.worlds.lock() {
            worlds.insert(page, world);
        }
        if page == PageId::Run {
            self.event(Event::CursorWorld(world));
            self.list_frames(page);
        }
        Ok(())
    }

    fn script(&self, page: PageId, operation: &str, args: Value) -> Result<Value, PageError> {
        let world = self.world(page)?;
        let number = |value: &Value| value.as_u64().and_then(|id| u32::try_from(id).ok());
        let request = match operation {
            "measure" => PageRequest::Measure(world),
            "snapshot" => PageRequest::Snapshot(world),
            "cursor" => {
                let point = args.as_array().and_then(|point| {
                    Some((point[0].as_f64()?, point[1].as_f64()?, point[2].as_bool()?))
                });
                // Full Agent draws the run's cursor over the tab's picture as it moves.
                if page == PageId::Run {
                    self.event(Event::Cursor(point));
                }
                PageRequest::Cursor(world, point)
            }
            "scroll" => PageRequest::Scroll(world, args),
            "target" => PageRequest::Target(
                world,
                number(&args[0]).ok_or_else(|| PageError::new("No node was named."))?,
                args[1].as_bool().unwrap_or(false),
            ),
            "read" => PageRequest::Read(
                world,
                number(&args).ok_or_else(|| PageError::new("No node was named."))?,
            ),
            "choose" => PageRequest::Choose(world, args.as_str().unwrap_or_default().to_owned()),
            "paste" => PageRequest::Paste(world, args),
            // Any other operation of the page script, as a frame of another site is asked (`cef_page/frames.rs`):
            // the harness asks the main frame for `frame_box` (where such a frame is, to click a node in it) and
            // `input` (a dropdown a click names takes the keyboard without its native list). Before 2.8.1 both were
            // refused here, so each click on a node of Apple's sign-up form was told it was covered and each click on
            // a dropdown opened a native menu (the debug relay's run of 2026-12-21 09:04).
            other => PageRequest::Script {
                world,
                operation: other.to_owned(),
                args,
            },
        };
        let reply = self.ask(page, request).map_err(failed)?;
        match (page, reply.pointer("/result/value")) {
            (_, Some(value)) => Ok(value.clone()),
            // A page read out of sight that gave no value is one not ready to read, which its
            // reading says in its own words.
            (PageId::Research(_), None) => Ok(Value::Null),
            (PageId::Run, None) => Err(PageError::new("The page observation was unavailable.")),
        }
    }

    fn picture(&self, page: PageId) -> Result<Vec<u8>, PageError> {
        let value = match page {
            PageId::Run => self.call_for(
                |reply| Event::Page(PageRequest::Screenshot, reply),
                PICTURE_WAIT,
            ),
            PageId::Research(index) => self.call_for(
                |reply| Event::ResearchPage(index, PageRequest::Screenshot, reply),
                PICTURE_WAIT,
            ),
        }
        .map_err(failed)?;
        let data = value["data"]
            .as_str()
            .ok_or_else(|| PageError::new("Chromium returned an empty screenshot."))?;
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|error| PageError::new(error.to_string()))
    }

    fn shot(&self, shot: Shot) -> Result<Vec<u8>, PageError> {
        self.keep(shot)
    }

    fn downloads(&self) -> Result<Vec<Download>, PageError> {
        self.listed(None)
    }

    fn download(&self, url: &str) -> Result<(), PageError> {
        self.listed(Some(url.to_owned())).map(|_| ())
    }

    fn real_input(&self) -> bool {
        true
    }

    fn input(&self, input: Input) -> Result<(), PageError> {
        let page = |request| self.ask(PageId::Run, request).map(|_| ()).map_err(failed);
        match input {
            Input::Mouse {
                event,
                x,
                y,
                button,
                held,
                clicks,
                modifiers,
            } => {
                let kind = match event {
                    MouseEvent::Moved => "mouseMoved",
                    MouseEvent::Pressed => "mousePressed",
                    MouseEvent::Released => "mouseReleased",
                };
                let button = match button {
                    MouseButton::None => "none",
                    MouseButton::Left => "left",
                    MouseButton::Middle => "middle",
                    MouseButton::Right => "right",
                };
                page(PageRequest::Mouse(
                    json!({ "type": kind, "x": x, "y": y, "button": button,
                    "buttons": held, "clickCount": clicks, "modifiers": modifiers }),
                ))
            }
            Input::Wheel { x, y, dx, dy } => page(PageRequest::Mouse(json!({
                "type": "mouseWheel", "x": x, "y": y, "deltaX": dx, "deltaY": dy
            }))),
            Input::Key { chord } => {
                let mut params = input::key(&chord).map_err(PageError::new)?;
                page(PageRequest::Key(params.clone()))?;
                params["type"] = json!("keyUp");
                params["text"] = json!("");
                if let Some(map) = params.as_object_mut() {
                    map.remove("commands");
                }
                page(PageRequest::Key(params))
            }
            Input::Text(text) => page(PageRequest::Type(text)),
        }
    }

    fn navigate(&self, to: Navigation) -> Result<Value, PageError> {
        let command = match to {
            Navigation::Load(url) => NavigationCommand::Load(url),
            Navigation::Back => NavigationCommand::Back,
            Navigation::Forward => NavigationCommand::Forward,
            Navigation::Reload { ignore_cache: true } => NavigationCommand::ReloadIgnoringCache,
            Navigation::Reload {
                ignore_cache: false,
            } => NavigationCommand::Reload,
            Navigation::Stop => NavigationCommand::Stop,
            Navigation::Find {
                text,
                forward,
                next,
            } => NavigationCommand::Find {
                text,
                forward,
                next,
            },
        };
        self.call(|reply| Event::Navigate(command, reply))
            .map_err(failed)
    }

    fn tab_state(&self) -> Result<Value, PageError> {
        self.call(Event::TabState).map_err(failed)
    }

    fn tabs(&self) -> Result<Value, PageError> {
        self.call(Event::Tabs).map_err(failed)
    }

    fn tab(&self, action: &Kind) -> Result<Value, PageError> {
        self.call(|reply| Event::TabAction(action.clone(), reply))
            .map_err(failed)
    }

    fn open_research(&self, urls: Vec<String>) -> Result<Value, PageError> {
        self.call(|reply| Event::OpenResearch(urls, reply))
            .map_err(failed)
    }

    fn close_research(&self) {
        if let Ok(mut worlds) = self.worlds.lock() {
            worlds.retain(|page, _| *page == PageId::Run);
        }
        if let Ok(mut frames) = self.frames.lock() {
            frames.retain(|page, _| *page == PageId::Run);
        }
        self.event(Event::CloseResearch);
    }

    fn files(&self, ask: FileAsk) -> Result<Value, PageError> {
        let page = |request| self.ask(PageId::Run, request).map_err(failed);
        let target = |handle: FileHandle| match handle {
            FileHandle::Node(node) => FileTarget::Node(node),
            FileHandle::Object(object) => FileTarget::Object(object),
        };
        match ask {
            FileAsk::Hold(hold) => page(PageRequest::InterceptFiles(hold)),
            FileAsk::TakeChooser => page(PageRequest::TakeFileChooser),
            // The control as a handle of the page's, or none when the node is no file control.
            FileAsk::Control { node, role, name } => {
                let found = page(PageRequest::FileControl {
                    world: self.world(PageId::Run)?,
                    id: node,
                    role,
                    name,
                })?;
                Ok(found
                    .pointer("/result/objectId")
                    .filter(|_| found.get("exceptionDetails").is_none())
                    .cloned()
                    .unwrap_or(Value::Null))
            }
            FileAsk::Disabled(FileHandle::Object(object)) => {
                let disabled = page(PageRequest::FileDisabled(object))?;
                Ok(json!(
                    disabled.pointer("/result/value").and_then(Value::as_bool) == Some(true)
                ))
            }
            FileAsk::Disabled(FileHandle::Node(_)) => Ok(json!(false)),
            FileAsk::Set { control, path } => page(PageRequest::SetFiles {
                control: target(control),
                path: path.to_string_lossy().into_owned(),
            }),
        }
    }

    fn session_fetch(&self, request: SessionFetch) -> Result<Value, PageError> {
        let request = SessionRequest {
            url: request.url,
            method: request.method,
            body: request.body,
            headers: request.headers,
        };
        self.call_for(|reply| Event::SessionFetch(request, reply), FETCH_WAIT)
            .map_err(failed)
    }

    fn site_page(&self, call: SitePage) -> Result<Value, PageError> {
        self.site_function(call)
    }

    fn session_cookies(&self, address: &str) -> Result<Value, PageError> {
        self.call(|reply| Event::SessionLogin(address.to_owned(), reply))
            .map_err(failed)
    }

    fn asked(&self, page: PageId) -> Option<Vec<Asked>> {
        let (frame, document) = self.frames.lock().ok()?.get(&page).cloned()?;
        let told = self.ask(page, PageRequest::Asked { frame, document }).ok()?;
        Some(told.as_array()?.iter().map(asked).collect())
    }

    fn frames(&self, page: PageId) -> Result<Vec<ChildFrame>, PageError> {
        self.other_frames(page)
    }

    fn frame_script(
        &self,
        page: PageId,
        frame: &str,
        operation: &str,
        args: Value,
    ) -> Result<Value, PageError> {
        self.other_script(page, frame, operation, args)
    }

    fn looked(&self) {
        self.event(Event::Observed);
    }
}
