//! What a page asks the network for while an agent works in it, and whether it has come: the documents, scripts, style sheets and
//! data that may change what it shows, and the channels it keeps open. A look of a run waits for what the run's own action made the
//! page ask for (`sid_harness::browse::Page::asked`).

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use serde_json::{Value, json};

/// How long one that has come is still told of.
const KEPT: Duration = Duration::from_secs(10);
/// With more of them than this, those that came long ago are let go at once: nobody may ask for the list for hours.
const MANY: usize = 1000;
/// What a page asked for before anybody listened is not known. After so long it is no news of the page any more.
const UNHEARD: Duration = Duration::from_millis(1500);

struct One {
    began: Instant,
    /// When it came, or failed to.
    ended: Option<Instant>,
    /// The document that asked for it; a document is its own. A socket is not told with one.
    of: String,
    /// The frame it is to be the document of.
    document_of: Option<String>,
    /// It is a channel, which stays open.
    stays: bool,
}

#[derive(Default)]
pub(crate) struct Asked {
    all: HashMap<String, One>,
    /// Since when the page's requests are heard of.
    since: Option<Instant>,
    /// The document the page showed when it was asked last.
    shown: String,
}

impl Asked {
    /// The page's requests are heard of from now on.
    pub(crate) fn begin(&mut self) {
        *self = Self { since: Some(Instant::now()), ..Self::default() };
    }

    /// Takes in a Network event of DevTools.
    pub(crate) fn event(&mut self, method: &str, params: &Value) {
        let word = |name: &str| params[name].as_str().unwrap_or_default();
        let (id, kind) = (word("requestId"), word("type"));
        match method {
            "Network.requestWillBeSent" if matches!(kind, "Document" | "Stylesheet" | "Script" | "XHR" | "Fetch" | "EventSource") => {
                let document_of = (kind == "Document").then(|| word("frameId").to_owned());
                self.add(id, word("loaderId"), document_of, kind == "EventSource");
            }
            "Network.webSocketCreated" => self.add(id, "", None, true),
            // A document has come with its answer: the end of one that goes to a process of its own is told there.
            "Network.responseReceived" if kind == "Document" => self.end(id),
            "Network.loadingFinished" | "Network.loadingFailed" | "Network.webSocketClosed" => self.end(id),
            _ => {}
        }
    }

    fn add(&mut self, id: &str, of: &str, document_of: Option<String>, stays: bool) {
        if self.all.len() >= MANY {
            self.let_go();
        }
        // A redirect goes on under the same id.
        self.all.entry(id.to_owned()).or_insert_with(|| One { began: Instant::now(), ended: None, of: of.to_owned(), document_of, stays });
    }

    fn end(&mut self, id: &str) {
        if let Some(one) = self.all.get_mut(id) {
            one.ended.get_or_insert_with(Instant::now);
        }
    }

    fn let_go(&mut self) {
        self.all.retain(|_, one| one.ended.is_none_or(|ended| ended.elapsed() < KEPT));
    }

    /// Those of the last seconds and all that are still to come, for a page whose main `frame` shows `document` (its loader, which is
    /// also the id of the request for it): `[{began, ended, leaves, stays}]`, the times in milliseconds ago. Null when that is not
    /// known yet.
    pub(crate) fn listing(&mut self, frame: &str, document: &str) -> Value {
        if self.shown != document {
            // What the documents before this one asked for is nobody's now, and its end may never be told.
            let came = self.all.get(document).and_then(|one| one.ended);
            self.all.retain(|_, one| one.of == document || came.is_some_and(|came| one.began >= came));
            document.clone_into(&mut self.shown);
        }
        if !self.all.contains_key(document) && self.since.is_none_or(|since| since.elapsed() < UNHEARD) {
            return Value::Null;
        }
        self.let_go();
        let ago = |at: Instant| at.elapsed().as_millis() as u64;
        self.all
            .values()
            .map(|one| {
                json!({
                    "began": ago(one.began),
                    "ended": one.ended.map(ago),
                    "leaves": one.document_of.as_deref() == Some(frame),
                    "stays": one.stays,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A page whose main frame `main` shows the document `d1`, asked for and come while somebody listened.
    fn page() -> Asked {
        let mut asked = Asked::default();
        asked.begin();
        sent(&mut asked, "d1", "Document", "d1", "main");
        asked.event("Network.responseReceived", &json!({"requestId": "d1", "type": "Document"}));
        asked
    }

    fn sent(asked: &mut Asked, id: &str, kind: &str, document: &str, frame: &str) {
        asked.event("Network.requestWillBeSent", &json!({"requestId": id, "type": kind, "loaderId": document, "frameId": frame}));
    }

    fn end(asked: &mut Asked, how: &str, id: &str) {
        asked.event(how, &json!({"requestId": id}));
    }

    /// How many are told of, how many of them are still to come, how many take the page elsewhere and how many stay open.
    fn told(asked: &mut Asked, document: &str) -> [usize; 4] {
        let list = asked.listing("main", document);
        let list = list.as_array().unwrap_or_else(|| panic!("not known"));
        let count = |is: &dyn Fn(&Value) -> bool| list.iter().filter(|one| is(one)).count();
        [
            list.len(),
            count(&|one| one["ended"].is_null()),
            count(&|one| one["leaves"] == true && one["ended"].is_null()),
            count(&|one| one["stays"] == true),
        ]
    }

    #[test]
    fn what_may_change_the_page_is_told_until_it_has_come_or_failed() {
        let mut asked = page();
        for (id, kind) in [("1", "Fetch"), ("2", "XHR"), ("3", "Script"), ("4", "Stylesheet"), ("5", "Image"), ("6", "Font"), ("7", "Ping"), ("8", "Preflight")] {
            sent(&mut asked, id, kind, "d1", "main");
        }
        assert_eq!(told(&mut asked, "d1"), [5, 4, 0, 0], "the document and the four that say or draw something");
        // The answer of one that is no document is its beginning only.
        asked.event("Network.responseReceived", &json!({"requestId": "1", "type": "Fetch"}));
        assert_eq!(told(&mut asked, "d1")[1], 4);
        end(&mut asked, "Network.loadingFinished", "1");
        end(&mut asked, "Network.loadingFailed", "2");
        end(&mut asked, "Network.loadingFinished", "5");
        assert_eq!(told(&mut asked, "d1"), [5, 2, 0, 0]);
    }

    #[test]
    fn a_page_leaves_with_the_next_document_of_its_main_frame_until_that_is_answered() {
        let mut asked = page();
        sent(&mut asked, "f1", "Document", "f1", "inner");
        assert_eq!(told(&mut asked, "d1"), [2, 1, 0, 0], "a frame of the page goes somewhere, not the page");
        sent(&mut asked, "d2", "Document", "d2", "main");
        assert_eq!(told(&mut asked, "d1"), [3, 2, 1, 0]);
        // A redirect goes on under the same id, and is the same request.
        let began = asked.all["d2"].began;
        sent(&mut asked, "d2", "Document", "d2", "main");
        assert_eq!(asked.all["d2"].began, began);
        asked.event("Network.responseReceived", &json!({"requestId": "d2", "type": "Document"}));
        assert_eq!(told(&mut asked, "d1"), [3, 1, 0, 0]);
    }

    #[test]
    fn a_channel_is_told_as_one_that_stays() {
        let mut asked = page();
        sent(&mut asked, "e", "EventSource", "d1", "main");
        end(&mut asked, "Network.webSocketCreated", "w");
        assert_eq!(told(&mut asked, "d1"), [3, 2, 0, 2]);
        end(&mut asked, "Network.webSocketClosed", "w");
        assert_eq!(told(&mut asked, "d1"), [3, 1, 0, 2]);
    }

    #[test]
    fn what_the_document_before_asked_for_is_let_go_with_it() {
        let mut asked = page();
        // A request that is never answered and a socket, whose end is not told when the page goes to another process.
        sent(&mut asked, "poll", "Fetch", "d1", "main");
        end(&mut asked, "Network.webSocketCreated", "w");
        sent(&mut asked, "d2", "Document", "d2", "main");
        assert_eq!(told(&mut asked, "d1"), [4, 3, 1, 1]);
        asked.event("Network.responseReceived", &json!({"requestId": "d2", "type": "Document"}));
        std::thread::sleep(Duration::from_millis(2));
        sent(&mut asked, "own", "Fetch", "d2", "main");
        sent(&mut asked, "f2", "Document", "f2", "inner");
        sent(&mut asked, "of-frame", "Fetch", "f2", "inner");
        assert_eq!(told(&mut asked, "d2"), [4, 3, 0, 0], "the new document, what it asked for, and its frame with what that asked for");
        // Back to the first, which the browser kept: nothing was asked for, and nothing of the second is waited for.
        asked.since = Instant::now().checked_sub(UNHEARD);
        assert_eq!(told(&mut asked, "d1"), [0, 0, 0, 0]);
    }

    #[test]
    fn one_that_came_long_ago_is_no_longer_told_of_and_one_still_to_come_is() {
        let mut asked = page();
        let long_ago = Instant::now().checked_sub(Duration::from_secs(30)).unwrap();
        for id in 0..MANY {
            sent(&mut asked, &id.to_string(), "Fetch", "d1", "main");
        }
        for (id, one) in &mut asked.all {
            one.began = long_ago;
            one.ended = (id != "7").then_some(long_ago);
        }
        sent(&mut asked, "new", "Fetch", "d1", "main");
        assert_eq!(asked.all.len(), 2, "let go as soon as there are many, whether anybody asks or not");
        asked.since = Some(long_ago);
        let list = asked.listing("main", "d1");
        let times: Vec<u64> = list.as_array().unwrap().iter().map(|one| one["began"].as_u64().unwrap()).collect();
        assert!(times.iter().any(|ago| *ago >= 30_000) && times.iter().any(|ago| *ago < 1000), "{times:?}");
    }

    #[test]
    fn a_page_nobody_listened_to_from_the_beginning_is_not_said_to_be_quiet_at_first() {
        let mut asked = Asked::default();
        assert_eq!(asked.listing("main", "d1"), Value::Null, "nobody listens yet");
        asked.begin();
        sent(&mut asked, "1", "Fetch", "d1", "main");
        assert_eq!(asked.listing("main", "d1"), Value::Null, "it may have asked for something before");
        asked.since = Instant::now().checked_sub(UNHEARD);
        assert_eq!(told(&mut asked, "d1"), [1, 1, 0, 0]);
    }
}
