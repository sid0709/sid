use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::{Rc, Weak},
    time::{Duration, Instant},
};

use cef::*;
use serde_json::{Value, json};

use super::URL;

pub(super) struct Connection {
    target: BrowserHost,
    ids: Rc<Cell<i32>>,
    frontend: RefCell<Option<Frame>>,
    pending: RefCell<HashMap<i32, i64>>,
    lookup: Cell<Option<(i32, Instant)>>,
    selected: Cell<Option<i64>>,
    ready: Cell<bool>,
    connected: Cell<bool>,
    pub(super) close_requested: Cell<bool>,
}

impl Connection {
    pub(super) fn new(target: BrowserHost, ids: Rc<Cell<i32>>) -> Self {
        Self {
            target,
            ids,
            frontend: RefCell::default(),
            pending: RefCell::default(),
            lookup: Cell::default(),
            selected: Cell::default(),
            ready: Cell::default(),
            connected: Cell::new(true),
            close_requested: Cell::default(),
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
        self.lookup.set(Some((id, Instant::now())));
        if self
            .target
            .send_dev_tools_message(Some(message.to_string().as_bytes()))
            == 0
        {
            self.lookup.set(None);
        }
    }

    pub(super) fn ready_for_layout(&self) -> bool {
        self.lookup
            .get()
            .is_none_or(|(_, at)| at.elapsed() >= Duration::from_millis(250))
    }

    pub(super) fn ready(&self, frame: Frame) {
        if self.connected.get() {
            self.frontend.replace(Some(frame));
            self.ready.set(true);
            self.reveal_selection();
        }
    }

    pub(super) fn disconnect(&self) {
        if !self.connected.replace(false) {
            return;
        }
        self.frontend.take();
        self.pending.borrow_mut().clear();
        if self.ready.get()
            && self
                .target
                .browser()
                .is_some_and(|browser| browser.is_valid() != 0)
        {
            for method in ["Overlay.disable", "Debugger.disable", "Runtime.disable"] {
                self.target.execute_dev_tools_method(
                    crate::automation::next_id(&self.ids),
                    Some(&CefString::from(method)),
                    None,
                );
            }
        }
    }

    fn receive(&self, mut message: Value) {
        if let Some(id) = message["id"].as_i64().and_then(|id| i32::try_from(id).ok()) {
            if self.lookup.get().is_some_and(|(lookup, _)| lookup == id) {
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
        }
        self.dispatch(message);
    }

    fn reveal_selection(&self) {
        if self.ready.get()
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
            frame.execute_java_script(Some(&script), Some(&CefString::from(URL)), 1);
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
