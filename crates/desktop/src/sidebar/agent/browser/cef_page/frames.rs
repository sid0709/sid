//! The run's tab's frames of other sites, for the harness's page script (`Page::frames`, `Page::frame_script`).
//! Chromium keeps a frame that shows another site's document in a process of its own, which the page script of the
//! main frame cannot enter; the engine attaches the agent's DevTools session to each such frame and runs the script
//! there (`engine_cef` `automation/frames.rs`).

use std::time::Duration;

use engine_cef::PageRequest;
use serde_json::Value;
use sid_harness::browse::{ChildFrame, PageError, PageId};

use super::{super::Event, CefPage, failed};

/// How long a frame of another site is given to answer: a look does not wait long on one that is stuck.
const FRAME_WAIT: Duration = Duration::from_secs(3);

/// A frame of another site on the run's tab, which Chromium keeps in a process of its own: the agent's DevTools
/// session reaches it by a session of its own (`engine_cef::automation` `frames.rs`).
pub(super) struct OtherFrame {
    session: String,
    frame: String,
    url: String,
    /// The page script's world there, once one was made in this look.
    world: Option<i64>,
}

impl CefPage {
    /// Lists the run's tab's frames of other sites afresh, as a look begins: the agent's session is attached to them
    /// the first time, and the page script's world in one is made when this look first asks of it (`frame_world`),
    /// so a page whose frames the harness never reads (no frame element of another site on its map) costs one ask.
    pub(super) fn list_frames(&self, page: PageId) {
        let ask = |request: PageRequest| self.call_for(move |reply| Event::Page(request, reply), FRAME_WAIT);
        let mut listing = ask(PageRequest::ChildFrames).unwrap_or_default();
        if listing["attached"] != true && ask(PageRequest::AttachFrames).is_ok() {
            listing = ask(PageRequest::ChildFrames).unwrap_or_default();
        }
        let others = listing["frames"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|frame| {
                Some(OtherFrame {
                    session: frame["session"].as_str()?.to_owned(),
                    frame: frame["frame"].as_str()?.to_owned(),
                    url: frame["url"].as_str().unwrap_or_default().to_owned(),
                    world: None,
                })
            })
            .collect();
        if let Ok(mut all) = self.others.lock() {
            all.insert(page, others);
        }
    }

    /// The page script's world in a frame of another site of this look, made the first time it is asked for.
    fn frame_world(&self, page: PageId, session: &str) -> Result<i64, PageError> {
        let known = self.others.lock().ok().and_then(|all| {
            let other = all.get(&page)?.iter().find(|other| other.session == session)?;
            Some((other.frame.clone(), other.world))
        });
        let Some((frame, world)) = known else {
            return Err(PageError::new("That frame is no longer on the page."));
        };
        if let Some(world) = world {
            return Ok(world);
        }
        let request = PageRequest::FrameWorld {
            session: session.to_owned(),
            frame,
        };
        let context = self
            .call_for(|reply| Event::Page(request, reply), FRAME_WAIT)
            .map_err(failed)?;
        let world = context["executionContextId"]
            .as_i64()
            .ok_or_else(|| PageError::new("The frame is not ready to read."))?;
        if let Ok(mut all) = self.others.lock()
            && let Some(other) = all
                .get_mut(&page)
                .and_then(|others| others.iter_mut().find(|other| other.session == session))
        {
            other.world = Some(world);
        }
        Ok(world)
    }

    /// The run's tab's frames of other sites of this look (`Page::frames`).
    pub(super) fn other_frames(&self, page: PageId) -> Result<Vec<ChildFrame>, PageError> {
        let all = self.others.lock().map_err(|_| PageError::new("The frames are not at hand."))?;
        Ok(all
            .get(&page)
            .map(|others| {
                others
                    .iter()
                    .map(|other| ChildFrame {
                        id: other.session.clone(),
                        url: other.url.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    /// The page script's `operation` in a frame of another site (`Page::frame_script`).
    pub(super) fn other_script(
        &self,
        page: PageId,
        frame: &str,
        operation: &str,
        args: Value,
    ) -> Result<Value, PageError> {
        let world = self.frame_world(page, frame)?;
        let request = PageRequest::FrameScript {
            session: frame.to_owned(),
            world,
            operation: operation.to_owned(),
            args,
        };
        let reply = self
            .call_for(|reply| Event::Page(request, reply), FRAME_WAIT)
            .map_err(failed)?;
        Ok(reply.pointer("/result/value").cloned().unwrap_or(Value::Null))
    }
}
