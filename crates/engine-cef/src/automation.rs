//! In-process CEF DevTools transport. No port or additional browser process is opened.

mod annotate;
mod answers;
mod interaction;
mod limits;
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
    /// A request of the agent's own, made from the page of the site it goes to (`site_call.js`): `{url, method, body, headers,
    /// like}`, `like` naming a request of `Traffic` whose headers go with it.
    SiteCall(Value),
}

/// A file control, as DevTools names it.
pub enum FileTarget {
    /// The remote object of `PageRequest::FileControl`.
    Object(String),
    /// The node that asked for a held picker.
    Node(i64),
}

impl PageRequest {
    fn protocol(self) -> (&'static str, Value) {
        match self {
            Self::Translation(request) => request.protocol(),
            Self::Interact(request) => request.protocol(),
            Self::Limit(request) => request.protocol(),
            Self::Annotate(request) => request.protocol(),
            Self::Frame => ("Page.getFrameTree", json!({})),
            Self::UserAgent(agent) => (
                "Emulation.setUserAgentOverride",
                json!({ "userAgent": agent }),
            ),
            Self::TimeZone(zone) => (
                "Emulation.setTimezoneOverride",
                json!({ "timezoneId": zone }),
            ),
            // Without `enabled`, DevTools clears the override and the page is as it was.
            Self::ForceDark(true) => (
                "Emulation.setAutoDarkModeOverride",
                json!({ "enabled": true }),
            ),
            Self::ForceDark(false) => ("Emulation.setAutoDarkModeOverride", json!({})),
            Self::NavigationHistory => ("Page.getNavigationHistory", json!({})),
            Self::LayoutMetrics => ("Page.getLayoutMetrics", json!({})),
            Self::Archive => ("Page.captureSnapshot", json!({ "format": "mhtml" })),
            Self::Capture(None) => (
                "Page.captureScreenshot",
                json!({ "format": "png", "fromSurface": true }),
            ),
            Self::Capture(Some((width, height))) => (
                "Page.captureScreenshot",
                json!({
                    "format": "png", "fromSurface": true, "captureBeyondViewport": true,
                    "clip": { "x": 0, "y": 0, "width": width, "height": height, "scale": 1 }
                }),
            ),
            Self::GoToHistoryEntry(entry) => {
                ("Page.navigateToHistoryEntry", json!({ "entryId": entry }))
            }
            Self::Function { world, source, argument } => site_function::protocol(world, &source, &argument),
            Self::World(frame_id) => (
                "Page.createIsolatedWorld",
                json!({ "frameId": frame_id, "worldName": "Sid Agent Panel" }),
            ),
            Self::SearchDescription => (
                "Runtime.evaluate",
                json!({
                    "expression": r#"(() => {
                        const link = document.head?.querySelector('link[rel~="search" i][type="application/opensearchdescription+xml" i][href]');
                        return link ? {page: location.href, href: link.href.slice(0, 2049), name: (link.title || document.title).slice(0, 100)} : null;
                    })()"#,
                    "returnByValue": true,
                    "silent": true
                }),
            ),
            Self::LassoPicture {
                x,
                y,
                width,
                height,
            } => (
                "Page.captureScreenshot",
                json!({
                    "format": "jpeg", "quality": 80, "fromSurface": true, "captureBeyondViewport": false,
                    "clip": { "x": x, "y": y, "width": width, "height": height, "scale": (1200.0 / width.max(height)).min(1.0) }
                }),
            ),
            Self::Screenshot => (
                "Page.captureScreenshot",
                json!({ "format": "jpeg", "quality": 80, "fromSurface": true, "captureBeyondViewport": false }),
            ),
            Self::Measure(world) => evaluate(world, "measure", Value::Null),
            Self::Snapshot(world) => {
                let (method, mut params) = evaluate(world, "snapshot", Value::Null);
                let snapshot = params["expression"].as_str().unwrap();
                let frame = include_str!("automation/next_frame.js");
                params["expression"] = json!(format!("({frame})(() => {snapshot})"));
                params["awaitPromise"] = json!(true);
                (method, params)
            }
            Self::Cursor(world, point) => evaluate(world, "cursor", json!(point)),
            Self::Scroll(world, scroll) => evaluate(world, "scroll", scroll),
            Self::Target(world, id, reveal) => evaluate(world, "target", json!([id, reveal])),
            Self::Read(world, id) => evaluate(world, "read", json!(id)),
            Self::Choose(world, option) => evaluate(world, "choose", json!(option)),
            Self::Mouse(params) => ("Input.dispatchMouseEvent", params),
            Self::Key(params) => ("Input.dispatchKeyEvent", params),
            Self::IsIdle => (
                "Runtime.evaluate",
                json!({"expression": "document.visibilityState === 'hidden' && navigator.mediaSession?.playbackState !== 'playing' && ![...document.querySelectorAll('audio, video')].some(media => !media.paused && !media.ended)", "returnByValue": true, "silent": true}),
            ),
            Self::IsAudible => (
                "Runtime.evaluate",
                json!({"expression": "[...document.querySelectorAll('audio, video')].some(media => !media.paused && !media.ended && !media.muted) || navigator.mediaSession?.playbackState === 'playing'", "returnByValue": true, "silent": true}),
            ),
            Self::CollectGarbage => ("HeapProfiler.collectGarbage", json!({})),
            Self::ClearCookies => ("Network.clearBrowserCookies", json!({})),
            Self::ClearOrigin(origin) => (
                "Storage.clearDataForOrigin",
                json!({ "origin": origin, "storageTypes": "all" }),
            ),
            Self::Type(text) => ("Input.insertText", json!({ "text": text })),
            Self::Paste(world, args) => {
                let (method, mut params) = evaluate(world, "paste", args);
                params["awaitPromise"] = json!(true);
                (method, params)
            }
            Self::InterceptFiles(on) => (
                "Page.setInterceptFileChooserDialog",
                json!({ "enabled": on }),
            ),
            Self::TakeFileChooser | Self::Traffic(_) => {
                unreachable!("the transport answers it itself")
            }
            Self::SiteCall(spec) => (
                "Runtime.evaluate",
                json!({
                    "expression": format!("({SITE_CALL})({spec})"),
                    "awaitPromise": true,
                    "returnByValue": true,
                    "silent": true,
                }),
            ),
            Self::FileControl {
                world,
                id,
                role,
                name,
            } => {
                let (method, mut params) = evaluate(world, "file_control", json!([id, role, name]));
                params["returnByValue"] = json!(false);
                (method, params)
            }
            Self::FileDisabled(object) => (
                "Runtime.callFunctionOn",
                json!({
                    "objectId": object,
                    "functionDeclaration": "function() { return !!this.disabled; }",
                    "returnByValue": true,
                    "silent": true,
                }),
            ),
            Self::SetFiles { control, path } => {
                let params = match control {
                    FileTarget::Object(object) => json!({ "files": [path], "objectId": object }),
                    FileTarget::Node(node) => json!({ "files": [path], "backendNodeId": node }),
                };
                ("DOM.setFileInputFiles", params)
            }
        }
    }
}

fn evaluate(world: i64, operation: &str, args: Value) -> (&'static str, Value) {
    // The page script is the harness's, the one every platform runs (docs/agent-core.md H3.1).
    // Arguments are JSON data from typed operations.
    let script = sid_harness::page::SCRIPT;
    let expression = format!("({script})({operation:?}, {args})");
    (
        "Runtime.evaluate",
        json!({ "contextId": world, "expression": expression, "returnByValue": true, "silent": true }),
    )
}

type Pending = Rc<RefCell<HashMap<i32, (Instant, Sender<PageReply>)>>>;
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
    early: Rc<RefCell<answers::Early>>,
}

/// The script of a request of the agent's own (`PageRequest::SiteCall`): the harness's, which every
/// platform runs (docs/agent-core.md H3.2).
const SITE_CALL: &str = sid_harness::conduct::toolbox::SITE_CALL;
/// How long a request of the agent's own may take, and the most of its answer that comes back.
const SITE_CALL_MS: u64 = 30_000;
const SITE_CALL_LIMIT: usize = 4 * 1024 * 1024;

impl DevTools {
    pub(crate) fn attach(host: &BrowserHost) -> Option<Self> {
        let pending = Pending::default();
        let chooser = Chooser::default();
        let traffic = Rc::new(RefCell::new(traffic::Traffic::default()));
        let early = Rc::new(RefCell::new(answers::Early::default()));
        let mut observer = Observer::new(
            pending.clone(),
            chooser.clone(),
            traffic.clone(),
            early.clone(),
        );
        Some(Self {
            _registration: host.add_dev_tools_message_observer(Some(&mut observer))?,
            pending,
            chooser,
            traffic,
            early,
        })
    }

    /// Keeps the requests the page's own scripts make of its site from now on (`traffic.rs`), once a page.
    pub(crate) fn watch(&self, host: &BrowserHost, ids: &Cell<i32>) {
        if std::mem::replace(&mut self.traffic.borrow_mut().watching, true) {
            return;
        }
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
            PageRequest::Traffic(id) => {
                let _ = reply.send(Ok(self.traffic.borrow().listing(id.as_deref())));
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
            pending.retain(|_, (at, _)| at.elapsed() < Duration::from_secs(40));
            pending.insert(id, (Instant::now(), reply));
        }
    }
}

wrap_dev_tools_message_observer! {
    struct Observer { pending: Pending, chooser: Chooser, traffic: Rc<RefCell<traffic::Traffic>>, early: Rc<RefCell<answers::Early>> }

    impl DevToolsMessageObserver {
        fn on_dev_tools_event(
            &self,
            browser: Option<&mut Browser>,
            method: Option<&CefString>,
            params: Option<&[u8]>,
        ) {
            let Some(method) = method.map(|method| method.to_string()) else { return };
            let read = || params.and_then(|bytes| serde_json::from_slice(bytes).ok()).unwrap_or_else(|| json!({}));
            if method.starts_with("Network.") {
                // A request the page's own script made has finished: its body is asked for, and kept when it comes.
                let asked = self.traffic.borrow_mut().event(&method, &read());
                if let (Some(request), Some(host)) = (asked, browser.and_then(|browser| browser.host())) {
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
                Some((_, reply)) => { let _ = reply.send(answers::reply(success, result)); }
                // Answered while its request was still being sent: its caller takes it when the call returns.
                None => self.early.borrow_mut().keep(id, success, result),
            }
        }

        fn on_dev_tools_agent_detached(&self, _browser: Option<&mut Browser>) {
            for (_, (_, reply)) in self.pending.borrow_mut().drain() {
                let _ = reply.send(Err("Chromium closed the page connection.".into()));
            }
        }
    }
}
