use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::{Rc, Weak},
};

use browser_core::EngineEvent;
use cef::*;
use serde_json::{Value, json};

use crate::devtools::FRONTEND;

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
        }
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
        if command.get("method").and_then(Value::as_str) == Some("Overlay.enable") {
            self.overlay_enable.set(Some(id));
        }
        command.insert("id".into(), json!(id));
        self.pending.borrow_mut().insert(id, frontend_id);
        if self
            .target
            .send_dev_tools_message(Some(Value::Object(command).to_string().as_bytes()))
            == 0
        {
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
            self.frontend.replace(Some(frame));
            self.ready.set(true);
            for script in self.queued.take() {
                self.execute(&script);
            }
        }
    }

    pub(super) fn disconnect(&self) {
        if !self.connected.replace(false) {
            return;
        }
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
            message["id"] = json!(frontend_id);
            self.dispatch(message);
            if self.overlay_enable.get() == Some(id) {
                self.overlay_enable.set(None);
                self.overlay_ready.set(true);
                self.reveal_selection();
            }
            return;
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
        if let Some(frame) = frontend {
            let encoded = Value::String(message.to_string());
            let script = CefString::from(format!(
                "(globalThis.DevToolsAPI ?? globalThis.InspectorFrontendAPI)?.dispatchMessage({encoded});"
            ).as_str());
            frame.execute_java_script(Some(&script), Some(&CefString::from(FRONTEND)), 1);
        }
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
