//! The run's tab's frames of other origins, for the harness's page script (`Page::frames`, `Page::frame_script`). The
//! page script of the main frame cannot enter a frame that shows another origin's document. Chromium keeps such a
//! frame in the page's own process when it is of the same site, and in a process of its own when it is of another
//! site. Apple's form is of the first kind (appleid.apple.com inside account.apple.com): the run of 2.7.1 on
//! 2026-12-21 found no frame to read in it, as only frames in processes of their own were looked for. A frame of the
//! first kind is in the page's frame tree and the page's own DevTools session reaches it; the engine attaches the
//! agent's session to each of the second kind, a session of its own (`engine_cef` `automation/frames.rs`).

use std::time::Duration;

use engine_cef::PageRequest;
use serde_json::Value;
use sid_harness::browse::{ChildFrame, PageError, PageId};

use super::{super::Event, CefPage, PAGE_WAIT, failed};

/// How long a frame of another origin is given to answer: a look does not wait long on one that is stuck. What is done in it
/// over a time (a form filled in) has a page's.
const FRAME_WAIT: Duration = Duration::from_secs(3);

/// A frame of another origin on the run's tab.
pub(super) struct OtherFrame {
    /// The harness's name for it: its session when it has one, else its frame id.
    id: String,
    /// The DevTools session that reaches it, when Chromium keeps it in a process of its own; none for a frame in the
    /// page's own process, which the page's own session reaches.
    session: Option<String>,
    frame: String,
    url: String,
    /// The page script's world there, once one was made in this look.
    world: Option<i64>,
}

/// The frames of the page's frame tree (`Page.getFrameTree`) that show a web document of another origin than the main
/// frame's, in the tree's order: frames in the page's own process that its page script cannot enter.
pub(super) fn of_other_origins(tree: &Value) -> Vec<(String, String)> {
    let origin = tree["frame"]["securityOrigin"].as_str().unwrap_or_default();
    let mut found = Vec::new();
    walk(tree, origin, &mut found);
    found
}

fn walk(node: &Value, origin: &str, found: &mut Vec<(String, String)>) {
    for child in node["childFrames"].as_array().into_iter().flatten() {
        let frame = &child["frame"];
        if let (Some(id), Some(url)) = (frame["id"].as_str(), frame["url"].as_str())
            && url.starts_with("http")
            && frame["securityOrigin"].as_str().is_some_and(|own| own != origin)
        {
            found.push((id.to_owned(), url.to_owned()));
        }
        walk(child, origin, found);
    }
}

impl CefPage {
    /// Lists the run's tab's frames of other origins afresh, as a look begins: those in the page's process that its
    /// frame tree showed (`inside`, kept by `Page::frame`), and those in processes of their own, which the agent's
    /// session is attached to the first time. The page script's world in one is made when this look first asks of it
    /// (`frame_world`), so a page whose frames the harness never reads (no frame element of another origin on its map)
    /// costs one ask.
    pub(super) fn list_frames(&self, page: PageId) {
        let ask = |request: PageRequest| self.call_for(move |reply| Event::Page(request, reply), FRAME_WAIT);
        let mut listing = ask(PageRequest::ChildFrames).unwrap_or_default();
        let mut error = None;
        if listing["attached"] != true {
            match ask(PageRequest::AttachFrames) {
                Ok(_) => listing = ask(PageRequest::ChildFrames).unwrap_or_default(),
                Err(why) => error = Some(why),
            }
        }
        let mut others: Vec<OtherFrame> = listing["frames"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|frame| {
                let session = frame["session"].as_str()?.to_owned();
                Some(OtherFrame {
                    id: session.clone(),
                    session: Some(session),
                    frame: frame["frame"].as_str()?.to_owned(),
                    url: frame["url"].as_str().unwrap_or_default().to_owned(),
                    world: None,
                })
            })
            .collect();
        let inside = self.inside.lock().ok().and_then(|inside| inside.get(&page).cloned()).unwrap_or_default();
        for (frame, url) in inside {
            if !others.iter().any(|other| other.frame == frame) {
                others.push(OtherFrame { id: frame.clone(), session: None, frame, url, world: None });
            }
        }
        if let Ok(mut all) = self.others.lock() {
            all.insert(page, others);
        }
        if let Ok(mut kept) = self.attach_error.lock() {
            *kept = error;
        }
    }

    /// The page script's world in a frame of another origin of this look, made the first time it is asked for, and
    /// the session that reaches the frame when it has one of its own.
    fn frame_world(&self, page: PageId, id: &str) -> Result<(i64, Option<String>), PageError> {
        let known = self.others.lock().ok().and_then(|all| {
            let other = all.get(&page)?.iter().find(|other| other.id == id)?;
            Some((other.session.clone(), other.frame.clone(), other.world))
        });
        let Some((session, frame, world)) = known else {
            return Err(PageError::new("That frame is no longer on the page."));
        };
        if let Some(world) = world {
            return Ok((world, session));
        }
        let request = match &session {
            Some(session) => PageRequest::FrameWorld {
                session: session.clone(),
                frame,
            },
            None => PageRequest::World(frame),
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
                .and_then(|others| others.iter_mut().find(|other| other.id == id))
        {
            other.world = Some(world);
        }
        Ok((world, session))
    }

    /// The run's tab's frames of other origins of this look (`Page::frames`). None listed when Chromium would not
    /// attach the agent's session to the page's frames is that error, which the harness tells in the look's record.
    pub(super) fn other_frames(&self, page: PageId) -> Result<Vec<ChildFrame>, PageError> {
        let listed: Vec<ChildFrame> = self
            .others
            .lock()
            .ok()
            .and_then(|all| {
                let others = all.get(&page)?;
                Some(others.iter().map(|other| ChildFrame { id: other.id.clone(), url: other.url.clone() }).collect())
            })
            .unwrap_or_default();
        let error = self.attach_error.lock().ok().and_then(|kept| kept.clone());
        match error {
            Some(why) if listed.is_empty() => Err(PageError::new(format!(
                "Chromium did not attach to the page's frames of other sites: {why}"
            ))),
            _ => Ok(listed),
        }
    }

    /// The page script's `operation` in a frame of another origin (`Page::frame_script`): in the frame's own session,
    /// or in the page's for a frame in the page's process.
    pub(super) fn other_script(
        &self,
        page: PageId,
        frame: &str,
        operation: &str,
        args: Value,
    ) -> Result<Value, PageError> {
        let (world, session) = self.frame_world(page, frame)?;
        let wait = if sid_harness::page::answers_later(operation) { PAGE_WAIT } else { FRAME_WAIT };
        let operation = operation.to_owned();
        let request = match session {
            Some(session) => PageRequest::FrameScript { session, world, operation, args },
            None => PageRequest::Script { world, operation, args },
        };
        let reply = self
            .call_for(|reply| Event::Page(request, reply), wait)
            .map_err(failed)?;
        Ok(reply.pointer("/result/value").cloned().unwrap_or(Value::Null))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::of_other_origins;

    #[test]
    fn the_frames_of_other_origins_in_the_pages_process_are_found_in_its_frame_tree() {
        // Apple's sign-up page: its form is a frame of the same site and another origin, with a frame of the page's own
        // origin and a blank one beside it, and a frame of a third origin inside the form.
        let tree = json!({
            "frame": {"id": "MAIN", "url": "https://account.apple.com/account", "securityOrigin": "https://account.apple.com"},
            "childFrames": [
                {"frame": {"id": "FORM", "url": "https://appleid.apple.com/widget/account/", "securityOrigin": "https://appleid.apple.com"},
                 "childFrames": [{"frame": {"id": "SHIELD", "url": "https://idmsa.apple.com/shield", "securityOrigin": "https://idmsa.apple.com"}}]},
                {"frame": {"id": "OWN", "url": "https://account.apple.com/x", "securityOrigin": "https://account.apple.com"}},
                {"frame": {"id": "BLANK", "url": "about:blank", "securityOrigin": "://"}}
            ]
        });
        let found: Vec<String> = of_other_origins(&tree).into_iter().map(|(id, _)| id).collect();
        assert_eq!(found, ["FORM", "SHIELD"]);
        assert!(of_other_origins(&json!({"frame": {"id": "MAIN"}})).is_empty());
    }
}
