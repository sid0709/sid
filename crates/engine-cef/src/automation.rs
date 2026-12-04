//! In-process CEF DevTools transport. No port or additional browser process is opened.

mod interaction;
mod translation;

pub use interaction::PageInteraction;
pub use translation::TranslationRequest;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::mpsc::Sender,
    time::{Duration, Instant},
};

use cef::*;
use serde_json::{Value, json};

pub type PageReply = Result<Value, String>;

pub enum PageRequest {
    Frame,
    World(String),
    Translation(TranslationRequest),
    Interact(PageInteraction),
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
    Read(i64, u32),
    Choose(i64, String),
    Mouse(Value),
    Key(Value),
    Type(String),
    ClearCache,
    ClearCookies,
    ClearOrigin(String),
    IsIdle,
    CollectGarbage,
}

impl PageRequest {
    fn protocol(self) -> (&'static str, Value) {
        match self {
            Self::Translation(request) => request.protocol(),
            Self::Interact(request) => request.protocol(),
            Self::Frame => ("Page.getFrameTree", json!({})),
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
            Self::Snapshot(world) => evaluate(world, "snapshot", Value::Null),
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
            Self::CollectGarbage => ("HeapProfiler.collectGarbage", json!({})),
            Self::ClearCache => ("Network.clearBrowserCache", json!({})),
            Self::ClearCookies => ("Network.clearBrowserCookies", json!({})),
            Self::ClearOrigin(origin) => (
                "Storage.clearDataForOrigin",
                json!({ "origin": origin, "storageTypes": "all" }),
            ),
            Self::Type(text) => ("Input.insertText", json!({ "text": text })),
        }
    }
}

fn evaluate(world: i64, operation: &str, args: Value) -> (&'static str, Value) {
    // The script is bundled with CEF's adapter. Arguments are JSON data from typed operations.
    let script = include_str!("automation/page.js");
    let expression = format!("({script})({operation:?}, {args})");
    (
        "Runtime.evaluate",
        json!({ "contextId": world, "expression": expression, "returnByValue": true, "silent": true }),
    )
}

type Pending = Rc<RefCell<HashMap<i32, (Instant, Sender<PageReply>)>>>;

pub(crate) fn next_id(counter: &Cell<i32>) -> i32 {
    let id = counter.get().checked_add(1).unwrap_or(1);
    counter.set(id);
    id
}

pub(crate) struct DevTools {
    _registration: Registration,
    pending: Pending,
}

impl DevTools {
    pub(crate) fn attach(host: &BrowserHost) -> Option<Self> {
        let pending = Pending::default();
        let mut observer = Observer::new(pending.clone());
        Some(Self {
            _registration: host.add_dev_tools_message_observer(Some(&mut observer))?,
            pending,
        })
    }

    pub(crate) fn send(
        &self,
        host: &BrowserHost,
        id: i32,
        request: PageRequest,
        reply: Sender<PageReply>,
    ) {
        let (method, params) = request.protocol();
        let encoded = params.to_string();
        let parsed = parse_json_buffer(Some(encoded.as_bytes()), JsonParserOptions::RFC);
        let Some(mut params) = parsed.as_ref().and_then(ImplValue::dictionary) else {
            let _ = reply.send(Err(format!(
                "Chromium could not read the parameters for {method}."
            )));
            return;
        };
        // CEF assigns an ID synchronously and delivers its result on the UI thread asynchronously.
        let id =
            host.execute_dev_tools_method(id, Some(&CefString::from(method)), Some(&mut params));
        if id == 0 {
            let _ = reply.send(Err(format!("Chromium could not start {method}.")));
        } else {
            let mut pending = self.pending.borrow_mut();
            pending.retain(|_, (at, _)| at.elapsed() < Duration::from_secs(40));
            pending.insert(id, (Instant::now(), reply));
        }
    }
}

wrap_dev_tools_message_observer! {
    struct Observer { pending: Pending }

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            id: i32,
            success: i32,
            result: Option<&[u8]>,
        ) {
            let Some((_, reply)) = self.pending.borrow_mut().remove(&id) else { return; };
            let result = result.filter(|bytes| !bytes.is_empty())
                .map_or(Ok(Value::Null), serde_json::from_slice)
                .map_err(|error| error.to_string())
                .and_then(|value| {
                    if success == 0 {
                        Err(value["message"].as_str().unwrap_or("Chromium rejected the page request.").to_owned())
                    } else if value.get("exceptionDetails").is_some() {
                        Err("The page changed or could not complete the requested operation.".into())
                    } else {
                        Ok(value)
                    }
                });
            let _ = reply.send(result);
        }

        fn on_dev_tools_agent_detached(&self, _browser: Option<&mut Browser>) {
            for (_, (_, reply)) in self.pending.borrow_mut().drain() {
                let _ = reply.send(Err("Chromium closed the page connection.".into()));
            }
        }
    }
}
