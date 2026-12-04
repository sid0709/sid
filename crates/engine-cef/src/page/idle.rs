use std::{
    cell::{Cell, RefCell},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

use cef::{
    CefString, ImplBrowser, ImplBrowserHost, ImplValue, JsonParserOptions, parse_json_buffer,
};

use crate::{PageReply, PageRequest};

use super::Page;

#[derive(Default)]
pub(super) struct Idle {
    since: Cell<Option<Instant>>,
    paused: Cell<bool>,
    probe: RefCell<Option<(Instant, Receiver<PageReply>)>>,
}

impl Page {
    pub(super) fn observe_visibility(&self, visible: bool) {
        if visible {
            self.resume();
        } else {
            self.idle.since.set(Some(Instant::now()));
        }
    }

    pub(crate) fn resume(&self) {
        self.idle.probe.borrow_mut().take();
        self.idle.since.set(None);
        if self.idle.paused.get() && self.set_lifecycle(false) {
            self.idle.paused.set(false);
            self.events.inactive(false);
        }
    }

    pub(crate) fn allow_background(&self) {
        self.resume();
        self.idle.since.set(Some(Instant::now()));
    }

    pub(crate) fn pause_when_idle(&mut self, wait: Duration) {
        if self.idle.paused.get() || self.closing || self.browser.is_loading() != 0 {
            return;
        }
        let Some(since) = self.idle.since.get() else {
            self.idle.since.set(Some(Instant::now()));
            return;
        };
        if since.elapsed() < wait {
            return;
        }
        let probe = self.idle.probe.borrow_mut().take();
        if let Some((at, reply)) = probe {
            match reply.try_recv() {
                Ok(Ok(value))
                    if value
                        .pointer("/result/value")
                        .and_then(serde_json::Value::as_bool)
                        == Some(true) =>
                {
                    if self.set_lifecycle(true) {
                        self.idle.paused.set(true);
                        self.events.inactive(true);
                        let (sender, _) = mpsc::channel();
                        self.devtools(PageRequest::CollectGarbage, sender);
                    }
                }
                Err(TryRecvError::Empty) if at.elapsed() < Duration::from_secs(3) => {
                    self.idle.probe.replace(Some((at, reply)));
                }
                _ => self.idle.since.set(Some(Instant::now())),
            }
        } else {
            let (sender, reply) = mpsc::channel();
            self.devtools(PageRequest::IsIdle, sender);
            self.idle.probe.replace(Some((Instant::now(), reply)));
        }
    }

    fn set_lifecycle(&self, pause: bool) -> bool {
        let Some(host) = self.host() else {
            return false;
        };
        let data: &[u8] = if pause {
            br#"{"state":"frozen"}"#
        } else {
            br#"{"state":"active"}"#
        };
        let Some(mut params) = parse_json_buffer(Some(data), JsonParserOptions::RFC)
            .and_then(|value| value.dictionary())
        else {
            return false;
        };
        host.execute_dev_tools_method(
            crate::automation::next_id(&self.protocol_id),
            Some(&CefString::from("Page.setWebLifecycleState")),
            Some(&mut params),
        ) != 0
    }
}
