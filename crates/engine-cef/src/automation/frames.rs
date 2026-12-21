//! The page's frames of other sites, for the agent's page script. Chromium keeps a frame that shows another site's
//! document in a process of its own, a DevTools target that the page's session does not reach: the page script ran in
//! the main frame only, and a form in such a frame (Apple's Create Your Apple Account, 2026-12-20) was not on the
//! agent's map. The agent's session attaches to each such frame (`Target.setAutoAttach`, flattened: one connection, a
//! session id on each message), keeps them as Chromium tells of them, and runs the page script there by a message of
//! the frame's session. CEF reads only the answers of the page's own session; an answer in a frame's session is read
//! here (`answer`).

use serde_json::{Value, json};

use super::PageReply;

/// The first request id of a frame's session: far above the ids of the page's own requests, which CEF numbers.
const FIRST_ID: i32 = 1 << 30;
/// How the session id begins in a message of a frame's session.
const SESSION_KEY: &[u8] = b"\"sessionId\":\"";
/// How much of the end of a message is searched for a frame's session id.
const TAIL: usize = 128;

/// The frames of other sites the agent's DevTools session is attached to.
#[derive(Default)]
pub(super) struct Frames {
    /// The session asked Chromium to attach it to the page's frames of other sites.
    pub(super) attached: bool,
    /// Each attached frame: its session, its frame id and its address.
    frames: Vec<(String, String, String)>,
    /// The last request id of a frame's session.
    last_id: i32,
}

impl Frames {
    /// What Chromium told of a frame of another site: attached, its address changed, detached.
    pub(super) fn event(&mut self, method: &str, params: &Value) {
        let info = &params["targetInfo"];
        match method {
            "Target.attachedToTarget" if info["type"] == "iframe" => {
                let (Some(session), Some(frame)) = (params["sessionId"].as_str(), info["targetId"].as_str()) else {
                    return;
                };
                self.frames.retain(|(kept, ..)| kept != session);
                let url = info["url"].as_str().unwrap_or_default();
                self.frames.push((session.to_owned(), frame.to_owned(), url.to_owned()));
            }
            "Target.detachedFromTarget" => {
                if let Some(session) = params["sessionId"].as_str() {
                    self.frames.retain(|(kept, ..)| kept != session);
                }
            }
            "Target.targetInfoChanged" => {
                if let (Some(frame), Some(url)) = (info["targetId"].as_str(), info["url"].as_str()) {
                    for kept in self.frames.iter_mut().filter(|kept| kept.1 == frame) {
                        kept.2 = url.to_owned();
                    }
                }
            }
            _ => {}
        }
    }

    /// The session was detached from the page: it is attached to nothing.
    pub(super) fn forget(&mut self) {
        self.attached = false;
        self.frames.clear();
    }

    /// The attached frames, as `PageRequest::ChildFrames` answers.
    pub(super) fn listing(&self) -> Value {
        let frames: Vec<Value> = self
            .frames
            .iter()
            .map(|(session, frame, url)| json!({ "session": session, "frame": frame, "url": url }))
            .collect();
        json!({ "attached": self.attached, "frames": frames })
    }

    /// A request in a frame's session, and its id.
    pub(super) fn message(&mut self, session: &str, (method, params): (&str, Value)) -> (i32, String) {
        self.last_id = match self.last_id.checked_add(1) {
            Some(next) if next > FIRST_ID => next,
            _ => FIRST_ID + 1,
        };
        let message = json!({ "id": self.last_id, "method": method, "params": params, "sessionId": session });
        (self.last_id, message.to_string())
    }
}

/// What a message in a frame's session says: `None` for a message of the page's own session, which CEF reads;
/// `Some(None)` for an event of a frame's, which nothing waits for; `Some(Some((id, reply)))` for an answer. Chromium
/// writes the session id last in each such message (`AppendString8EntryToCBORMap`), so only the end of a message is
/// searched for it, not a picture's megabytes.
pub(super) fn answer(message: &[u8]) -> Option<Option<(i32, PageReply)>> {
    let tail = &message[message.len().saturating_sub(TAIL)..];
    if !tail.windows(SESSION_KEY.len()).any(|window| window == SESSION_KEY) {
        return None;
    }
    let parsed: Value = serde_json::from_slice(message).ok()?;
    parsed.get("sessionId")?;
    let Some(id) = parsed["id"].as_i64().and_then(|id| i32::try_from(id).ok()) else {
        return Some(None);
    };
    let reply = match parsed.get("error") {
        Some(error) => Err(error["message"].as_str().unwrap_or("Chromium rejected the frame's request.").to_owned()),
        None if parsed["result"].get("exceptionDetails").is_some() => {
            Err("The frame changed or could not complete the requested operation.".into())
        }
        None => Ok(parsed["result"].clone()),
    };
    Some(Some((id, reply)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attached(frames: &mut Frames, session: &str, frame: &str, url: &str) {
        frames.event(
            "Target.attachedToTarget",
            &json!({ "sessionId": session, "targetInfo": { "type": "iframe", "targetId": frame, "url": url }, "waitingForDebugger": false }),
        );
    }

    #[test]
    fn the_frames_of_other_sites_are_kept_as_chromium_tells_of_them() {
        let mut frames = Frames { attached: true, ..Frames::default() };
        attached(&mut frames, "S1", "F1", "about:blank");
        attached(&mut frames, "S2", "F2", "https://ads.example/");
        frames.event("Target.attachedToTarget", &json!({ "sessionId": "W", "targetInfo": { "type": "worker", "targetId": "W" } }));
        frames.event("Target.targetInfoChanged", &json!({ "targetInfo": { "targetId": "F1", "url": "https://signin.example/" } }));
        frames.event("Target.detachedFromTarget", &json!({ "sessionId": "S2", "targetId": "F2" }));
        assert_eq!(
            frames.listing(),
            json!({ "attached": true, "frames": [{ "session": "S1", "frame": "F1", "url": "https://signin.example/" }] })
        );
        frames.forget();
        assert_eq!(frames.listing(), json!({ "attached": false, "frames": [] }));
    }

    #[test]
    fn a_request_in_a_frames_session_has_an_id_of_its_own_range_and_the_session() {
        let mut frames = Frames::default();
        let (first, message) = frames.message("S1", ("Runtime.evaluate", json!({ "expression": "1" })));
        let (second, _) = frames.message("S1", ("Runtime.evaluate", json!({})));
        assert!(first > FIRST_ID && second == first + 1);
        let sent: Value = serde_json::from_str(&message).unwrap();
        assert_eq!(sent["sessionId"], "S1");
        assert_eq!(sent["method"], "Runtime.evaluate");
    }

    #[test]
    fn an_answer_in_a_frames_session_is_read_here_and_the_pages_own_are_left_to_cef() {
        let result = br#"{"id":1073741825,"result":{"result":{"type":"string","value":"January"}},"sessionId":"AB12"}"#;
        let (id, reply) = answer(result).unwrap().unwrap();
        assert_eq!(id, 1_073_741_825);
        assert_eq!(reply.unwrap()["result"]["value"], "January");
        let error = br#"{"id":1073741826,"error":{"code":-32000,"message":"No frame with given id"},"sessionId":"AB12"}"#;
        assert_eq!(answer(error).unwrap().unwrap().1, Err("No frame with given id".into()));
        let event = br#"{"method":"Runtime.executionContextCreated","params":{},"sessionId":"AB12"}"#;
        assert!(answer(event).unwrap().is_none());
        // The page's own: an answer, and an event that names a session in its parameters.
        assert!(answer(br#"{"id":7,"result":{}}"#).is_none());
        assert!(answer(br#"{"method":"Target.detachedFromTarget","params":{"sessionId":"AB12","targetId":"F2"}}"#).is_none());
    }
}
