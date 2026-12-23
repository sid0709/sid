//! In-process CEF DevTools transport. No port or additional browser process is opened.

mod annotate;
mod answers;
mod asked;
mod frames;
mod interaction;
mod limits;
mod protocol;
mod site_function;
mod traffic;
mod translation;

pub use annotate::AnnotateRequest;
pub use interaction::PageInteraction;
pub use limits::LimitRequest;
pub(crate) use limits::commands as limit_commands;
pub use translation::TranslationRequest;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::mpsc::{self, Sender},
    time::{Duration, Instant},
};

use cef::*;
use serde_json::{Value, json};

use crate::runtime::Awaited;

pub type PageReply = Result<Value, String>;

pub enum PageRequest {
    Frame,
    World(String),
    /// A function of the harness's run with its argument in an isolated world of the page, awaited (`site_function.rs`).
    Function { world: i64, source: String, argument: Value },
    Translation(TranslationRequest),
    Interact(PageInteraction),
    /// A limit the profile puts on the page: a slower network or processor.
    Limit(LimitRequest),
    /// A command to the script that paints the page's highlights.
    Annotate(AnnotateRequest),
    Screenshot,
    LassoPicture {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    },
    SearchDescription,
    Measure(i64),
    Snapshot(i64),
    Cursor(i64, Option<(f64, f64, bool)>),
    Scroll(i64, Value),
    Target(i64, u32, bool),
    Paste(i64, Value),
    Read(i64, u32),
    Choose(i64, String),
    Mouse(Value),
    Key(Value),
    Type(String),
    ClearCookies,
    ClearOrigin(String),
    IsIdle,
    /// Whether the page is playing media, or its media session says so.
    IsAudible,
    CollectGarbage,
    /// Holds back the file pickers the page opens, keeping what the last one asked for, or lets
    /// them show again.
    InterceptFiles(bool),
    /// What the last held picker asked for, once; `null` when none was held since the last time.
    TakeFileChooser,
    /// The file control a node of the page map is or holds (`file_control` in `page.js`), as a
    /// remote object; `null` when the node is not one, moved or changed.
    FileControl {
        world: i64,
        id: u32,
        role: String,
        name: String,
    },
    /// Whether a file control is disabled.
    FileDisabled(String),
    /// Hands a file control a file on this computer.
    SetFiles {
        control: FileTarget,
        path: String,
    },
    /// The page's back and forward list: its entries and the current one.
    NavigationHistory,
    /// The page's sizes, its whole content included (`cssContentSize`).
    LayoutMetrics,
    /// A PNG of what shows, or of the whole page when its content size is given.
    Capture(Option<(f64, f64)>),
    /// A JPEG of a part of the page, whether it shows or not, in the browser's pixels from the page's top left, drawn at `scale`.
    Part { x: f64, y: f64, width: f64, height: f64, scale: f64 },
    /// Has the page shown as it prints: what it keeps for paper alone is laid out and loaded.
    AsPrinted,
    /// The page as it prints, a PDF.
    Print,
    /// The page and its resources as one MHTML file.
    Archive,
    /// Goes to an entry of that list, by its id.
    GoToHistoryEntry(i64),
    /// The user agent the page's scripts and requests see.
    UserAgent(String),
    /// The time zone the page's scripts see; empty, the computer's.
    TimeZone(String),
    /// Draws the page dark when it has no dark style of its own; false takes that back.
    ForceDark(bool),
    /// The requests the page's own scripts made of its site while an agent worked in it (`traffic.rs`); with an id, that one whole.
    Traffic(Option<String>),
    /// What the page asked the network for that may change what it shows, and whether it has come (`asked.rs`). The page's main frame,
    /// and the loader of the document that shows in it.
    Asked { frame: String, document: String },
    /// A request of the agent's own, made from the page of the site it goes to (`site_call.js`): `{url, method, body, headers,
    /// like}`, `like` naming a request of `Traffic` whose headers go with it.
    SiteCall(Value),
    /// Attaches the agent's session to the page's frames of other sites (`frames.rs`), so the page script runs in them.
    AttachFrames,
    /// The page's frames of other sites the session is attached to: `{attached, frames: [{session, frame, url}]}`.
    ChildFrames,
    /// An isolated world for the page script in a frame of another site, in the frame's session.
    FrameWorld { session: String, frame: String },
    /// The page script's `operation` in a frame of another site, in the world made there.
    FrameScript { session: String, world: i64, operation: String, args: Value },
    /// The page script's `operation` in a world of the page's own session: the world of a frame of another origin that
    /// Chromium keeps in the page's process (one of the same site), made by `World` with the frame's id.
    Script { world: i64, operation: String, args: Value },
}

/// A file control, as DevTools names it.
pub enum FileTarget {
    /// The remote object of `PageRequest::FileControl`.
    Object(String),
    /// The node that asked for a held picker.
    Node(i64),
}

/// The requests whose answer is waited for: when each was sent, who hears the answer, and that Chromium's work is done as
/// it comes until then.
type Pending = Rc<RefCell<HashMap<i32, (Instant, Sender<PageReply>, Awaited)>>>;
/// What the last file picker held back asked for.
type Chooser = Rc<RefCell<Option<Value>>>;

pub(crate) fn next_id(counter: &Cell<i32>) -> i32 {
    let id = counter.get().checked_add(1).unwrap_or(1);
    counter.set(id);
    id
}

pub(crate) struct DevTools {
    _registration: Registration,
    pending: Pending,
    chooser: Chooser,
    traffic: Rc<RefCell<traffic::Traffic>>,
    asked: Rc<RefCell<asked::Asked>>,
    early: Rc<RefCell<answers::Early>>,
    frames: Rc<RefCell<frames::Frames>>,
}

/// The script of a request of the agent's own (`PageRequest::SiteCall`): the harness's, which every
/// platform runs (docs/agent-core.md H3.2).
const SITE_CALL: &str = sid_harness::conduct::toolbox::SITE_CALL;
/// How long a request of the agent's own may take, and the most of its answer that comes back.
const SITE_CALL_MS: u64 = 30_000;
const SITE_CALL_LIMIT: usize = 4 * 1024 * 1024;

/// The events of the Network domain that `asked.rs` and `traffic.rs` take in.
const HEARD: [&str; 6] = [
    "Network.requestWillBeSent",
    "Network.responseReceived",
    "Network.loadingFinished",
    "Network.loadingFailed",
    "Network.webSocketCreated",
    "Network.webSocketClosed",
];

impl DevTools {
    pub(crate) fn attach(host: &BrowserHost) -> Option<Self> {
        let pending = Pending::default();
        let chooser = Chooser::default();
        let traffic = Rc::new(RefCell::new(traffic::Traffic::default()));
        let asked = Rc::new(RefCell::new(asked::Asked::default()));
        let early = Rc::new(RefCell::new(answers::Early::default()));
        let frames = Rc::new(RefCell::new(frames::Frames::default()));
        let mut observer = Observer::new(
            pending.clone(),
            chooser.clone(),
            traffic.clone(),
            asked.clone(),
            early.clone(),
            frames.clone(),
        );
        Some(Self {
            _registration: host.add_dev_tools_message_observer(Some(&mut observer))?,
            pending,
            chooser,
            traffic,
            asked,
            early,
            frames,
        })
    }

    /// Hears of the page's requests from now on (`asked.rs`) and keeps those its own scripts make of its site (`traffic.rs`), once a
    /// page.
    pub(crate) fn watch(&self, host: &BrowserHost, ids: &Cell<i32>) {
        if std::mem::replace(&mut self.traffic.borrow_mut().watching, true) {
            return;
        }
        self.asked.borrow_mut().begin();
        self.execute(
            host,
            next_id(ids),
            ("Network.enable", json!({})),
            mpsc::channel().0,
        );
    }

    pub(crate) fn send(
        &self,
        host: &BrowserHost,
        ids: &Cell<i32>,
        request: PageRequest,
        reply: Sender<PageReply>,
    ) {
        match request {
            PageRequest::TakeFileChooser => {
                let held = self.chooser.borrow_mut().take();
                let _ = reply.send(Ok(held.unwrap_or(Value::Null)));
                return;
            }
            PageRequest::ChildFrames => {
                let _ = reply.send(Ok(self.frames.borrow().listing()));
                return;
            }
            // Chromium tells of the frames it attaches the session to before it answers.
            PageRequest::AttachFrames => self.frames.borrow_mut().attached = true,
            PageRequest::FrameWorld { session, frame } => {
                let call = (
                    "Page.createIsolatedWorld",
                    json!({ "frameId": frame, "worldName": "Sid Agent Panel" }),
                );
                self.in_frame(host, &session, call, reply);
                return;
            }
            PageRequest::FrameScript {
                session,
                world,
                operation,
                args,
            } => {
                self.in_frame(host, &session, protocol::evaluate(world, &operation, args), reply);
                return;
            }
            PageRequest::Traffic(id) => {
                let _ = reply.send(Ok(self.traffic.borrow().listing(id.as_deref())));
                return;
            }
            PageRequest::Asked { frame, document } => {
                let _ = reply.send(Ok(self.asked.borrow_mut().listing(&frame, &document)));
                return;
            }
            PageRequest::SiteCall(mut spec) => {
                // The headers of the request it is like go with it, from here: their secrets never pass through the model.
                if let Some(like) = spec["like"].as_str().map(str::to_owned) {
                    let Some(headers) = self.traffic.borrow().headers_like(&like) else {
                        let _ = reply.send(Err(format!(
                            "No request {like} is kept for this page: list them again."
                        )));
                        return;
                    };
                    let own = spec["headers"].as_object().cloned().unwrap_or_default();
                    let mut merged: serde_json::Map<String, Value> = headers
                        .into_iter()
                        .map(|(name, value)| (name, json!(value)))
                        .collect();
                    merged.extend(own);
                    spec["headers"] = Value::Object(merged);
                }
                if let Some(headers) = spec["headers"].as_object_mut() {
                    headers.retain(|name, _| !traffic::browser_owned(&name.to_ascii_lowercase()));
                }
                spec["timeoutMs"] = json!(SITE_CALL_MS);
                spec["limit"] = json!(SITE_CALL_LIMIT);
                self.execute(
                    host,
                    next_id(ids),
                    PageRequest::SiteCall(spec).protocol(),
                    reply,
                );
                return;
            }
            PageRequest::InterceptFiles(on) => {
                self.chooser.borrow_mut().take();
                // Chromium tells of a held picker only while the page's events are on.
                if on {
                    self.execute(
                        host,
                        next_id(ids),
                        ("Page.enable", json!({})),
                        mpsc::channel().0,
                    );
                }
            }
            _ => {}
        }
        self.execute(host, next_id(ids), request.protocol(), reply);
    }

    /// Sends a request in a frame's session (`frames.rs`): its answer comes to the observer's `on_dev_tools_message`,
    /// which may be while it is being sent, so its caller waits under its id first.
    fn in_frame(
        &self,
        host: &BrowserHost,
        session: &str,
        call: (&'static str, Value),
        reply: Sender<PageReply>,
    ) {
        let (id, message) = self.frames.borrow_mut().message(session, call);
        {
            let mut pending = self.pending.borrow_mut();
            pending.retain(|_, (at, ..)| at.elapsed() < Duration::from_secs(40));
            pending.insert(id, (Instant::now(), reply, Awaited::new()));
        }
        if host.send_dev_tools_message(Some(message.as_bytes())) == 0 {
            let waiting = self.pending.borrow_mut().remove(&id);
            if let Some((_, reply, _)) = waiting {
                let _ = reply.send(Err("Chromium could not reach the frame.".into()));
            }
        }
    }

    fn execute(
        &self,
        host: &BrowserHost,
        id: i32,
        (method, params): (&'static str, Value),
        reply: Sender<PageReply>,
    ) {
        let encoded = params.to_string();
        let parsed = parse_json_buffer(Some(encoded.as_bytes()), JsonParserOptions::RFC);
        let Some(mut params) = parsed.as_ref().and_then(ImplValue::dictionary) else {
            let _ = reply.send(Err(format!(
                "Chromium could not read the parameters for {method}."
            )));
            return;
        };
        // CEF assigns the ID synchronously and delivers the result on the UI thread: later, or, for a method Chromium answers in its
        // own process, during this call, before the ID is known here. That answer is kept for this caller (`answers::Early`).
        let id =
            host.execute_dev_tools_method(id, Some(&CefString::from(method)), Some(&mut params));
        let early = self.early.borrow_mut().take(id);
        if id == 0 {
            let _ = reply.send(Err(format!("Chromium could not start {method}.")));
        } else if let Some((success, result)) = early {
            let _ = reply.send(answers::reply(success, result.as_deref()));
        } else {
            let mut pending = self.pending.borrow_mut();
            pending.retain(|_, (at, ..)| at.elapsed() < Duration::from_secs(40));
            pending.insert(id, (Instant::now(), reply, Awaited::new()));
        }
    }
}

wrap_dev_tools_message_observer! {
    struct Observer { pending: Pending, chooser: Chooser, traffic: Rc<RefCell<traffic::Traffic>>, asked: Rc<RefCell<asked::Asked>>, early: Rc<RefCell<answers::Early>>, frames: Rc<RefCell<frames::Frames>> }

    impl DevToolsMessageObserver {
        fn on_dev_tools_message(&self, _browser: Option<&mut Browser>, message: Option<&[u8]>) -> std::os::raw::c_int {
            // A message in a frame's session, which CEF cannot read: an answer goes to its caller, an event nowhere.
            let Some(found) = message.and_then(frames::answer) else { return 0 };
            if let Some((id, reply)) = found {
                let waiting = self.pending.borrow_mut().remove(&id);
                if let Some((_, waiting, _)) = waiting {
                    let _ = waiting.send(reply);
                }
            }
            1
        }

        fn on_dev_tools_event(
            &self,
            browser: Option<&mut Browser>,
            method: Option<&CefString>,
            params: Option<&[u8]>,
        ) {
            let Some(method) = method.map(|method| method.to_string()) else { return };
            let read = || params.and_then(|bytes| serde_json::from_slice(bytes).ok()).unwrap_or_else(|| json!({}));
            if method.starts_with("Network.") {
                // Most of them tell of what came of a request byte by byte, which nobody here asks for.
                if !HEARD.contains(&method.as_str()) {
                    return;
                }
                let params = read();
                self.asked.borrow_mut().event(&method, &params);
                // A request the page's own script made has finished: its body is asked for, and kept when it comes.
                let finished = self.traffic.borrow_mut().event(&method, &params);
                if let (Some(request), Some(host)) = (finished, browser.and_then(|browser| browser.host())) {
                    let encoded = json!({ "requestId": request }).to_string();
                    let parsed = parse_json_buffer(Some(encoded.as_bytes()), JsonParserOptions::RFC);
                    if let Some(mut params) = parsed.as_ref().and_then(ImplValue::dictionary) {
                        let id = host.execute_dev_tools_method(0, Some(&CefString::from("Network.getResponseBody")), Some(&mut params));
                        let early = self.early.borrow_mut().take(id);
                        if let Some((success, result)) = early {
                            answers::keep_body(&self.traffic, &request, success, result.as_deref());
                        } else if id != 0 {
                            self.traffic.borrow_mut().bodies.insert(id, request);
                        }
                    }
                }
                return;
            }
            if method == "Page.fileChooserOpened" {
                self.chooser.replace(Some(read()));
            }
            if method.starts_with("Target.") {
                self.frames.borrow_mut().event(&method, &read());
            }
        }

        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            id: i32,
            success: i32,
            result: Option<&[u8]>,
        ) {
            let body_of = self.traffic.borrow_mut().bodies.remove(&id);
            if let Some(request) = body_of {
                answers::keep_body(&self.traffic, &request, success, result);
                return;
            }
            let waiting = self.pending.borrow_mut().remove(&id);
            match waiting {
                Some((_, reply, _)) => { let _ = reply.send(answers::reply(success, result)); }
                // Answered while its request was still being sent: its caller takes it when the call returns.
                None => self.early.borrow_mut().keep(id, success, result),
            }
        }

        fn on_dev_tools_agent_detached(&self, _browser: Option<&mut Browser>) {
            self.frames.borrow_mut().forget();
            // It tells of no request any more either, until it is asked to again (`DevTools::watch`).
            self.traffic.borrow_mut().watching = false;
            *self.asked.borrow_mut() = asked::Asked::default();
            for (_, (_, reply, _)) in self.pending.borrow_mut().drain() {
                let _ = reply.send(Err("Chromium closed the page connection.".into()));
            }
        }
    }
}
