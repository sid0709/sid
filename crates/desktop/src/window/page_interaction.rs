use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

use browser_core::TabId;
use engine_cef::PageRequest;
use gpui::{AsyncWindowContext, Timer, WeakEntity};
use serde_json::Value;

use super::BrowserWindow;

pub(super) struct PageInteraction {
    pub(super) view: WeakEntity<BrowserWindow>,
    pub(super) tab: TabId,
    pub(super) address: String,
}

impl PageInteraction {
    pub(super) fn is_current(&self, browser: &BrowserWindow) -> bool {
        !browser.full_agent
            && browser
                .tabs
                .active()
                .is_some_and(|tab| tab.id == self.tab && tab.address == self.address)
    }

    pub(super) async fn world(&self, cx: &mut AsyncWindowContext) -> Result<i64, String> {
        let frame = self
            .request(PageRequest::Frame, Duration::from_secs(4), cx)
            .await?;
        let id = frame
            .pointer("/frameTree/frame/id")
            .and_then(Value::as_str)
            .ok_or("The page is unavailable.")?;
        let result = self
            .request(PageRequest::World(id.into()), Duration::from_secs(4), cx)
            .await?;
        result["executionContextId"]
            .as_i64()
            .ok_or_else(|| "The document changed.".into())
    }

    pub(super) async fn request(
        &self,
        request: PageRequest,
        timeout: Duration,
        cx: &mut AsyncWindowContext,
    ) -> Result<Value, String> {
        let (send, receive) = mpsc::channel();
        let sent = self
            .view
            .update_in(cx, |browser, _, _| {
                if !self.is_current(browser) {
                    return false;
                }
                browser.engine.agent_request(self.tab, request, send);
                true
            })
            .map_err(|error| error.to_string())?;
        if !sent {
            return Err("The selected page changed.".into());
        }
        let deadline = Instant::now() + timeout;
        loop {
            match receive.try_recv() {
                Ok(reply) => return reply,
                Err(mpsc::TryRecvError::Empty) if Instant::now() < deadline => {
                    Timer::after(Duration::from_millis(25)).await;
                }
                _ => return Err("Chromium did not finish the request.".into()),
            }
        }
    }
}
