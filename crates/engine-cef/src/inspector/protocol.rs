use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::{Rc, Weak},
    time::{Duration, Instant},
};

use browser_core::EngineEvent;
use cef::*;
use serde_json::{Value, json};

use super::log;
use crate::devtools::FRONTEND;

/// How long the front-end may send requests without one answer before the page is given up as
/// out of reach: an answer takes milliseconds when the front-end is joined to the page.
const SILENCE: Duration = Duration::from_secs(8);

/// How many requests, answers and events of a session are written to the log one by one.
const LOGGED: u32 = 40;
const LOGGED_EVENTS: u32 = 12;

/// What closing the front-end undoes on the page, as method and parameters. The page's session
/// outlives the front-end, which has set these for as long as it was open: Chrome's own tools
/// lose their session when they close, and these go with it. The overrides Sid sets itself (user
/// agent, time zone, dark mode) are not among them.
const RESET: [(&str, &str); 11] = [
    ("Overlay.disable", "{}"),
    ("Debugger.disable", "{}"),
    ("Runtime.disable", "{}"),
    ("Emulation.clearDeviceMetricsOverride", "{}"),
    ("Network.setCacheDisabled", r#"{"cacheDisabled":false}"#),
    ("Emulation.setScriptExecutionDisabled", r#"{"value":false}"#),
    ("Emulation.setTouchEmulationEnabled", r#"{"enabled":false}"#),
    (
        "Emulation.setEmitTouchEventsForMouse",
        r#"{"enabled":false}"#,
    ),
    ("Emulation.setFocusEmulationEnabled", r#"{"enabled":false}"#),
    (
        "Emulation.setEmulatedVisionDeficiency",
        r#"{"type":"none"}"#,
    ),
    ("Page.setBypassCSP", r#"{"enabled":false}"#),
];

pub(super) struct Connection {
    target: BrowserHost,
    ids: Rc<Cell<i32>>,
    /// The page's window events: a link of the front-end opens in a tab of that window.
    events: crate::client::Events,
    frontend: RefCell<Option<Frame>>,
    pending: RefCell<HashMap<i32, i64>>,
    lookup: Cell<Option<i32>>,
    selected: Cell<Option<i64>>,
    /// Scripts asked for before the front-end had shown itself.
    queued: RefCell<Vec<String>>,
    /// The front-end showed itself (`readyForTest`).
    ready: Cell<bool>,
    /// The message that turns the front-end's overlay on, until its answer comes: the front-end
    /// listens for a picked element only from then on.
    overlay_enable: Cell<Option<i32>>,
    overlay_ready: Cell<bool>,
    connected: Cell<bool>,
    pub(super) close_requested: Cell<bool>,
    /// What went each way, for the log and for telling a front-end with no page behind it.
    requests: Cell<u32>,
    replies: Cell<u32>,
    pushed: Cell<u32>,
    first_request: Cell<Option<Instant>>,
    /// When the front-end said it was ready.
    ready_at: Cell<Option<Instant>>,
    /// The question Sid itself asked the page's session when the tools were asked for, and when.
    probe: Cell<Option<(i32, Instant)>>,
    /// Whether the session answered it, and how long that took in milliseconds.
    probed: Cell<Option<u128>>,
}

impl Connection {
    pub(super) fn new(
        target: BrowserHost,
        ids: Rc<Cell<i32>>,
        events: crate::client::Events,
    ) -> Self {
        Self {
            target,
            ids,
            events,
            frontend: RefCell::default(),
            pending: RefCell::default(),
            lookup: Cell::default(),
            selected: Cell::default(),
            queued: RefCell::default(),
            ready: Cell::default(),
            overlay_enable: Cell::default(),
            overlay_ready: Cell::default(),
            connected: Cell::new(true),
            close_requested: Cell::default(),
            requests: Cell::default(),
            replies: Cell::default(),
            pushed: Cell::default(),
            first_request: Cell::default(),
            ready_at: Cell::default(),
            probe: Cell::default(),
            probed: Cell::default(),
        }
    }

    /// Asks the page's session a question that touches nothing (`Target.getTargetInfo`), so that
    /// the log says whether the session answers at all, whatever the front-end does.
    pub(super) fn probe(&self) {
        let id = crate::automation::next_id(&self.ids);
        let message = format!(r#"{{"id":{id},"method":"Target.getTargetInfo"}}"#);
        if self.target.send_dev_tools_message(Some(message.as_bytes())) == 0 {
            log::line("probe: Chromium would not send to the page's session");
        } else {
            self.probe.set(Some((id, Instant::now())));
        }
    }

    /// Why the front-end has no page behind it, when it has none: it asked and was not answered
    /// for long, or it said it was ready and never asked. Written to the log, with whether the
    /// page's session answered Sid's own question, the first time.
    pub(super) fn silent(&self) -> Option<&'static str> {
        if !self.connected.get() || self.replies.get() > 0 {
            return None;
        }
        let waited = |at: Option<Instant>| at.is_some_and(|at| at.elapsed() > SILENCE);
        let reason = if waited(self.first_request.get()) {
            "the page never answered the front-end"
        } else if self.requests.get() == 0 && waited(self.ready_at.get()) {
            "the front-end was ready and never asked the page anything"
        } else {
            return None;
        };
        if self.probed.take().is_none() {
            log::line("probe: the page's session did not answer Sid's own question either");
        }
        Some(reason)
    }

    /// A link of the front-end: a web address opens in a tab beside the page's.
    pub(super) fn open_tab(&self, address: &str) {
        if let Some(address) = browser_core::web_address(address) {
            self.events
                .send(EngineEvent::OpenTab(self.events.id(), address));
        }
    }

    /// Runs a script in the front-end once it has shown itself: at once when it has, else when
    /// it does.
    pub(super) fn run(&self, script: &str) {
        if !self.connected.get() {
            return;
        }
        if self.ready.get() {
            self.execute(script);
        } else {
            self.queued.borrow_mut().push(script.to_owned());
        }
    }

    fn execute(&self, script: &str) {
        let frontend = self.frontend.borrow().clone();
        if let Some(frame) = frontend {
            frame.execute_java_script(
                Some(&CefString::from(script)),
                Some(&CefString::from(FRONTEND)),
                1,
            );
        }
    }

    pub(super) fn send(&self, frame: Frame, message: &str) {
        if !self.connected.get() {
            return;
        }
        let Ok(Value::Object(mut command)) = serde_json::from_str(message) else {
            return;
        };
        let Some(frontend_id) = command.get("id").and_then(Value::as_i64) else {
            return;
        };
        self.frontend.replace(Some(frame));
        let id = crate::automation::next_id(&self.ids);
        let method = command.get("method").and_then(Value::as_str).unwrap_or("?");
        let sent = self.requests.get() + 1;
        self.requests.set(sent);
        if sent == 1 {
            self.first_request.set(Some(Instant::now()));
        }
        if sent <= LOGGED {
            log::line(&format!("request {sent}: {method}"));
        }
        if method == "Overlay.enable" {
            self.overlay_enable.set(Some(id));
        }
        command.insert("id".into(), json!(id));
        self.pending.borrow_mut().insert(id, frontend_id);
        if self
            .target
            .send_dev_tools_message(Some(Value::Object(command).to_string().as_bytes()))
            == 0
        {
            log::line("Chromium refused a request of the front-end");
            self.pending.borrow_mut().remove(&id);
            self.dispatch(json!({
                "id": frontend_id,
                "error": { "code": -32000, "message": "Chromium could not send the request." }
            }));
        }
    }

    pub(super) fn inspect(&self, x: i32, y: i32) {
        self.selected.set(None);
        let id = crate::automation::next_id(&self.ids);
        let message = json!({
            "id": id,
            "method": "DOM.getNodeForLocation",
            "params": { "x": x, "y": y, "includeUserAgentShadowDOM": true }
        });
        self.lookup.set(Some(id));
        if self
            .target
            .send_dev_tools_message(Some(message.to_string().as_bytes()))
            == 0
        {
            self.lookup.set(None);
        }
    }

    /// Whether the front-end has shown itself.
    pub(super) fn is_ready(&self) -> bool {
        self.ready.get()
    }

    pub(super) fn ready(&self, frame: Frame) {
        if self.connected.get() {
            log::line(&format!(
                "the front-end is ready ({} requests so far)",
                self.requests.get()
            ));
            self.frontend.replace(Some(frame));
            self.ready.set(true);
            self.ready_at.set(Some(Instant::now()));
            for script in self.queued.take() {
                self.execute(&script);
            }
        }
    }

    pub(super) fn disconnect(&self) {
        if !self.connected.replace(false) {
            return;
        }
        log::line(&format!(
            "closed: {} requests, {} answers, {} events",
            self.requests.get(),
            self.replies.get(),
            self.pushed.get()
        ));
        self.frontend.take();
        self.queued.borrow_mut().clear();
        self.pending.borrow_mut().clear();
        if self.ready.get()
            && self
                .target
                .browser()
                .is_some_and(|browser| browser.is_valid() != 0)
        {
            // The page's session outlives the front-end, so what the front-end set on the page
            // for as long as it was open is undone here, as closing Chrome's own tools does.
            for (method, params) in RESET {
                let id = crate::automation::next_id(&self.ids);
                let message = format!(r#"{{"id":{id},"method":"{method}","params":{params}}}"#);
                self.target.send_dev_tools_message(Some(message.as_bytes()));
            }
        }
    }

    fn receive(&self, mut message: Value) {
        if let Some(id) = message["id"].as_i64().and_then(|id| i32::try_from(id).ok()) {
            if let Some((probe, at)) = self.probe.get()
                && probe == id
            {
                self.probe.set(None);
                self.probed.set(Some(at.elapsed().as_millis()));
                log::line(&format!(
                    "probe: the page's session answered in {} ms ({})",
                    at.elapsed().as_millis(),
                    outcome(&message)
                ));
                return;
            }
            if self.lookup.get() == Some(id) {
                self.lookup.set(None);
                self.selected.set(
                    message
                        .pointer("/result/backendNodeId")
                        .and_then(Value::as_i64),
                );
                self.reveal_selection();
                return;
            }
            let Some(frontend_id) = self.pending.borrow_mut().remove(&id) else {
                return;
            };
            let answered = self.replies.get() + 1;
            self.replies.set(answered);
            if answered <= LOGGED {
                log::line(&format!("answer {answered}: {}", outcome(&message)));
            }
            message["id"] = json!(frontend_id);
            self.dispatch(message);
            if self.overlay_enable.get() == Some(id) {
                self.overlay_enable.set(None);
                self.overlay_ready.set(true);
                self.reveal_selection();
            }
            return;
        }
        let seen = self.pushed.get() + 1;
        self.pushed.set(seen);
        if seen <= LOGGED_EVENTS {
            log::line(&format!(
                "event {seen}: {}",
                message["method"].as_str().unwrap_or("?")
            ));
        }
        self.dispatch(message);
    }

    fn reveal_selection(&self) {
        if self.overlay_ready.get()
            && let Some(backend_node_id) = self.selected.take()
        {
            self.dispatch(json!({
                "method": "Overlay.inspectNodeRequested",
                "params": { "backendNodeId": backend_node_id }
            }));
        }
    }

    fn dispatch(&self, message: Value) {
        let frontend = self.frontend.borrow().clone();
        if frontend.is_none() && self.replies.get() + self.pushed.get() <= 1 {
            log::line("something came back before the front-end had shown a frame");
        }
        if let Some(frame) = frontend {
            let encoded = Value::String(message.to_string());
            let script = CefString::from(format!(
                "(globalThis.DevToolsAPI ?? globalThis.InspectorFrontendAPI)?.dispatchMessage({encoded});"
            ).as_str());
            frame.execute_java_script(Some(&script), Some(&CefString::from(FRONTEND)), 1);
        }
    }
}

/// What an answer says for the log: that it succeeded, or the error's code and words. The result
/// itself is never written down.
fn outcome(message: &Value) -> String {
    match message.get("error") {
        Some(error) => format!(
            "error {} {}",
            error["code"],
            error["message"].as_str().unwrap_or("")
        ),
        None => "ok".to_owned(),
    }
}

pub(super) fn observer(connection: &Rc<Connection>) -> DevToolsMessageObserver {
    Observer::new(Rc::downgrade(connection))
}

wrap_dev_tools_message_observer! {
    struct Observer { connection: Weak<Connection> }

    impl DevToolsMessageObserver {
        fn on_dev_tools_message(&self, _browser: Option<&mut Browser>, message: Option<&[u8]>) -> i32 {
            if let (Some(connection), Some(message)) = (self.connection.upgrade(), message)
                && connection.connected.get()
                && let Ok(message) = serde_json::from_slice::<Value>(message)
                && message.is_object()
            {
                connection.receive(message);
            }
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_is_logged_without_its_result() {
        assert_eq!(
            outcome(&json!({"id": 1, "result": {"secret": "page text"}})),
            "ok"
        );
        assert_eq!(
            outcome(&json!({"id": 2, "error": {"code": -32601, "message": "not found"}})),
            "error -32601 not found"
        );
    }

    #[test]
    fn every_reset_is_a_method_with_json_parameters() {
        for (method, params) in RESET {
            assert!(method.contains('.'), "{method} names a domain");
            let parsed: Value = serde_json::from_str(params).expect(method);
            assert!(parsed.is_object(), "{method} takes an object");
            // The message made from it is one the page's session takes.
            let message = format!(r#"{{"id":7,"method":"{method}","params":{params}}}"#);
            let message: Value = serde_json::from_str(&message).expect(method);
            assert_eq!(message["method"], method);
        }
    }

    #[test]
    fn a_reset_leaves_sids_own_overrides_alone() {
        for (method, _) in RESET {
            assert!(!method.contains("UserAgent"), "{method}");
            assert!(!method.contains("Timezone"), "{method}");
            assert!(!method.contains("AutoDarkMode"), "{method}");
        }
    }
}
