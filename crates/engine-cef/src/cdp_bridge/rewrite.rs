//! What the bridge changes in what Chromium's DevTools server says, and nothing else.
//!
//! Chromium reports a page as type `other` until it has been added to a tab strip, and Sid's
//! pages never are in one (they are hosted by Sid, not by a Chrome window). Playwright detaches
//! from an `other` target for good, and Puppeteer ignores it, so a program attached to Sid would
//! see no tab of Sid's that was open before it attached or opened while it was. Here such a
//! target is reported as the `page` it is.

use serde_json::{Value, json};

/// Pages of the DevTools front-end itself are `other` for a reason: they are tooling, not tabs.
const TOOLING: &str = "devtools://";

/// Whether this target info (or `/json/list` entry) is a page that Chromium has not typed yet.
fn is_untyped_page(info: &Value) -> bool {
    info["type"] == "other"
        && !info["url"]
            .as_str()
            .is_some_and(|url| url.starts_with(TOOLING))
}

/// Makes the target a `page` when it is one. Whether it changed.
fn fix_info(info: &mut Value) -> bool {
    let untyped = is_untyped_page(info);
    if untyped {
        info["type"] = json!("page");
    }
    untyped
}

/// A message of the protocol from Chromium, with every target in it typed. `None` when there is
/// nothing to change (most messages: only the ones that name a target are even parsed).
pub(super) fn fix_message(text: &str) -> Option<String> {
    if !text.contains("\"targetInfo") {
        return None;
    }
    let mut message: Value = serde_json::from_str(text).ok()?;
    let mut changed = false;
    for place in ["params", "result"] {
        if let Some(info) = message[place].get_mut("targetInfo") {
            changed |= fix_info(info);
        }
    }
    if let Some(infos) = message["result"]["targetInfos"].as_array_mut() {
        for info in infos {
            changed |= fix_info(info);
        }
    }
    changed.then(|| message.to_string())
}

/// The body of `/json`, `/json/list`, `/json/new` or `/json/version` with every target typed.
pub(super) fn fix_listing(body: &[u8]) -> Option<Vec<u8>> {
    let mut listing: Value = serde_json::from_slice(body).ok()?;
    let changed = match &mut listing {
        Value::Array(entries) => entries.iter_mut().fold(false, |any, e| fix_info(e) | any),
        entry => fix_info(entry),
    };
    changed
        .then(|| serde_json::to_vec_pretty(&listing).ok())
        .flatten()
}

/// The ids of the pages in a `/json/list` body (typed as `fix_listing` types them).
pub(super) fn page_ids(body: &[u8]) -> Vec<String> {
    let Ok(Value::Array(entries)) = serde_json::from_slice::<Value>(body) else {
        return Vec::new();
    };
    entries
        .into_iter()
        .filter(|entry| entry["type"] == "page" || is_untyped_page(entry))
        .filter_map(|entry| entry["id"].as_str().map(str::to_owned))
        .collect()
}

/// The target a message from Chromium says exists (`Target.targetCreated`, or the one a session
/// was attached to), so that the bridge knows what the client has been told.
pub(super) fn announced_target(text: &str) -> Option<String> {
    if !text.contains("\"targetInfo") {
        return None;
    }
    let message: Value = serde_json::from_str(text).ok()?;
    matches!(
        message["method"].as_str(),
        Some("Target.targetCreated" | "Target.attachedToTarget")
    )
    .then(|| {
        message["params"]["targetInfo"]["targetId"]
            .as_str()
            .map(str::to_owned)
    })
    .flatten()
}

/// A client's `Target.createTarget`: what it asked for, and how to answer it.
#[derive(Debug, PartialEq)]
pub(super) struct CreateTarget {
    pub id: Value,
    /// The session the client asked in (a session on the browser, not the connection itself).
    pub session: Option<String>,
    pub address: String,
}

/// The `Target.createTarget` in `text`, if it is one. Chromium would make a window of its own
/// for it; the bridge opens a tab of Sid's instead.
pub(super) fn create_target_call(text: &str) -> Option<CreateTarget> {
    if !text.contains("Target.createTarget") {
        return None;
    }
    let message: Value = serde_json::from_str(text).ok()?;
    if message["method"] != "Target.createTarget"
        || message["params"]["browserContextId"].is_string()
    {
        // A context the client made itself (`Target.createBrowserContext`) is Chromium's.
        return None;
    }
    let address = message["params"]["url"].as_str().unwrap_or_default();
    Some(CreateTarget {
        id: message["id"].clone(),
        session: message["sessionId"].as_str().map(str::to_owned),
        address: address.to_owned(),
    })
}

impl CreateTarget {
    /// The answer: the id of the page that was made, or why none was.
    pub fn reply(&self, made: Result<String, String>) -> String {
        let mut reply = match made {
            Ok(target) => json!({"id": self.id, "result": {"targetId": target}}),
            Err(why) => json!({"id": self.id, "error": {"code": -32000, "message": why}}),
        };
        if let Some(session) = &self.session {
            reply["sessionId"] = json!(session);
        }
        reply.to_string()
    }
}

/// Whether `address` is what Sid shows in a new tab: its Start Page, which Sid draws itself and
/// which is no web page, so there is no target for a program to drive.
pub(super) fn is_start_page(address: &str) -> bool {
    matches!(
        address.trim_end_matches('/'),
        "" | "about:blank" | "chrome://newtab" | "sid://newtab"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(kind: &str, url: &str) -> Value {
        json!({"targetId": "T1", "type": kind, "url": url, "browserContextId": "C"})
    }

    #[test]
    fn a_tab_of_sids_is_a_page_in_every_message_that_names_it() {
        let created =
            json!({"method": "Target.targetCreated", "params": {"targetInfo": info("other", "")}});
        let fixed: Value =
            serde_json::from_str(&fix_message(&created.to_string()).unwrap()).unwrap();
        assert_eq!(fixed["params"]["targetInfo"]["type"], "page");
        assert_eq!(fixed["params"]["targetInfo"]["targetId"], "T1");

        let attached = json!({"method": "Target.attachedToTarget", "params": {
            "sessionId": "S", "waitingForDebugger": true, "targetInfo": info("other", "https://a.example/")}});
        assert!(
            fix_message(&attached.to_string())
                .unwrap()
                .contains("\"page\"")
        );

        let listed = json!({"id": 3, "result": {"targetInfos": [info("other", ""), info("service_worker", "chrome-extension://x/b.js")]}});
        let fixed: Value =
            serde_json::from_str(&fix_message(&listed.to_string()).unwrap()).unwrap();
        assert_eq!(fixed["result"]["targetInfos"][0]["type"], "page");
        assert_eq!(fixed["result"]["targetInfos"][1]["type"], "service_worker");

        let one = json!({"id": 4, "result": {"targetInfo": info("other", "about:blank")}});
        assert!(fix_message(&one.to_string()).unwrap().contains("\"page\""));
    }

    #[test]
    fn what_is_not_a_tab_is_left_as_chromium_said() {
        let tooling = json!({"method": "Target.targetCreated", "params": {"targetInfo": info("other", "devtools://devtools/bundled/devtools_app.html")}});
        assert_eq!(fix_message(&tooling.to_string()), None);
        let page = json!({"method": "Target.targetCreated", "params": {"targetInfo": info("page", "https://a.example/")}});
        assert_eq!(fix_message(&page.to_string()), None);
        assert_eq!(
            fix_message(r#"{"method":"Page.frameNavigated","params":{}}"#),
            None
        );
        assert_eq!(fix_message("not json with \"targetInfo"), None);
    }

    #[test]
    fn the_listing_types_its_pages_and_names_them() {
        let body = json!([
            {"id": "A", "type": "other", "url": "", "webSocketDebuggerUrl": "ws://x"},
            {"id": "B", "type": "page", "url": "https://a.example/"},
            {"id": "C", "type": "service_worker", "url": "chrome-extension://x/b.js"},
            {"id": "D", "type": "other", "url": "devtools://devtools/bundled/x.html"},
        ])
        .to_string();
        let fixed = fix_listing(body.as_bytes()).unwrap();
        let listing: Value = serde_json::from_slice(&fixed).unwrap();
        assert_eq!(listing[0]["type"], "page");
        assert_eq!(listing[3]["type"], "other");
        assert_eq!(page_ids(&fixed), ["A", "B"]);
        assert_eq!(page_ids(body.as_bytes()), ["A", "B"]);
        assert_eq!(fix_listing(br#"{"Browser":"Chrome/1"}"#), None);
        assert_eq!(fix_listing(b"nope"), None);
    }

    #[test]
    fn a_new_tab_is_asked_for_and_answered_in_the_protocol() {
        let call = r#"{"id":7,"sessionId":"S","method":"Target.createTarget","params":{"url":"https://a.example/"}}"#;
        let asked = create_target_call(call).unwrap();
        assert_eq!(
            asked,
            CreateTarget {
                id: json!(7),
                session: Some("S".into()),
                address: "https://a.example/".into()
            }
        );
        let answer: Value = serde_json::from_str(&asked.reply(Ok("T9".into()))).unwrap();
        assert_eq!(
            answer,
            json!({"id": 7, "sessionId": "S", "result": {"targetId": "T9"}})
        );
        let blank = r#"{"id":8,"method":"Target.createTarget","params":{}}"#;
        let asked = create_target_call(blank).unwrap();
        assert!(is_start_page(&asked.address));
        let answer: Value = serde_json::from_str(&asked.reply(Err("no".into()))).unwrap();
        assert_eq!(answer["error"]["message"], "no");
        assert_eq!(answer.get("sessionId"), None);
        let own = r#"{"id":9,"method":"Target.createTarget","params":{"url":"about:blank","browserContextId":"X"}}"#;
        assert_eq!(create_target_call(own), None);
        assert_eq!(
            create_target_call(r#"{"id":1,"method":"Page.enable"}"#),
            None
        );
        assert!(is_start_page("about:blank") && is_start_page("chrome://newtab/"));
        assert!(!is_start_page("https://a.example/"));
    }

    #[test]
    fn what_the_client_was_told_is_known() {
        let created =
            json!({"method": "Target.targetCreated", "params": {"targetInfo": info("other", "")}});
        assert_eq!(
            announced_target(&created.to_string()).as_deref(),
            Some("T1")
        );
        let changed = json!({"method": "Target.targetInfoChanged", "params": {"targetInfo": info("page", "")}});
        assert_eq!(announced_target(&changed.to_string()), None);
    }
}
